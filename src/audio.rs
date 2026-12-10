//! Entrada -> rack -> saída com cpal. A entrada empurra amostras mono num
//! ring buffer sem lock (rtrb); o callback de saída puxa, processa e toca.

use crate::rack::Rack;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::sync::{Arc, Mutex};

pub type Log = Arc<Mutex<Vec<String>>>;

pub fn log(l: &Log, msg: impl Into<String>) {
    if let Ok(mut v) = l.lock() {
        v.push(msg.into());
        if v.len() > 2000 {
            v.drain(..500);
        }
    }
}

pub struct Dispositivos {
    pub entradas: Vec<String>,
    pub saidas: Vec<String>,
}

pub fn listar() -> Dispositivos {
    let host = cpal::default_host();
    let nomes = |it: Option<Vec<cpal::Device>>| -> Vec<String> {
        it.unwrap_or_default().iter().filter_map(|d| d.name().ok()).collect()
    };
    Dispositivos {
        entradas: nomes(host.input_devices().ok().map(|i| i.collect())),
        saidas: nomes(host.output_devices().ok().map(|i| i.collect())),
    }
}

pub struct Motor {
    _entrada: Stream,
    _saida: Stream,
}

fn achar(host: &cpal::Host, nome: &str, entrada: bool) -> Option<cpal::Device> {
    let mut it: Box<dyn Iterator<Item = cpal::Device>> = if entrada {
        Box::new(host.input_devices().ok()?)
    } else {
        Box::new(host.output_devices().ok()?)
    };
    it.find(|d| d.name().map(|n| n == nome).unwrap_or(false))
}

pub fn iniciar(rack: Arc<Mutex<Rack>>, entrada: &str, saida: &str, l: Log) -> Result<Motor, String> {
    let host = cpal::default_host();
    let din = achar(&host, entrada, true).ok_or("entrada não encontrada")?;
    let dout = achar(&host, saida, false).ok_or("saída não encontrada")?;
    let cfg_out = dout.default_output_config().map_err(|e| e.to_string())?;
    let fs = cfg_out.sample_rate();

    // A entrada precisa rodar na mesma taxa da saída.
    let cfg_in = din
        .supported_input_configs()
        .map_err(|e| e.to_string())?
        .find(|c| c.min_sample_rate() <= fs && fs <= c.max_sample_rate())
        .map(|c| c.with_sample_rate(fs))
        .ok_or_else(|| format!("a entrada não suporta {} Hz (a taxa da saída)", fs.0))?;

    rack.lock().unwrap().mudar_fs(fs.0 as f32);
    log(&l, format!("Iniciando: [{entrada}] -> [{saida}] a {} Hz", fs.0));

    let (prod, cons) = rtrb::RingBuffer::<f32>::new(fs.0 as usize / 2);

    let s_in = match cfg_in.sample_format() {
        SampleFormat::F32 => stream_entrada::<f32>(&din, &cfg_in.config(), prod, l.clone()),
        SampleFormat::I16 => stream_entrada::<i16>(&din, &cfg_in.config(), prod, l.clone()),
        SampleFormat::U16 => stream_entrada::<u16>(&din, &cfg_in.config(), prod, l.clone()),
        SampleFormat::I32 => stream_entrada::<i32>(&din, &cfg_in.config(), prod, l.clone()),
        f => Err(format!("formato de entrada não suportado: {f:?}")),
    }?;
    let s_out = match cfg_out.sample_format() {
        SampleFormat::F32 => stream_saida::<f32>(&dout, &cfg_out.config(), cons, rack, l.clone()),
        SampleFormat::I16 => stream_saida::<i16>(&dout, &cfg_out.config(), cons, rack, l.clone()),
        SampleFormat::U16 => stream_saida::<u16>(&dout, &cfg_out.config(), cons, rack, l.clone()),
        SampleFormat::I32 => stream_saida::<i32>(&dout, &cfg_out.config(), cons, rack, l.clone()),
        f => Err(format!("formato de saída não suportado: {f:?}")),
    }?;
    s_in.play().map_err(|e| e.to_string())?;
    s_out.play().map_err(|e| e.to_string())?;
    log(&l, "Stream iniciado.");
    Ok(Motor { _entrada: s_in, _saida: s_out })
}

fn stream_entrada<T>(d: &cpal::Device, cfg: &StreamConfig, mut prod: rtrb::Producer<f32>, l: Log) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let canais = cfg.channels as usize;
    let le = l.clone();
    d.build_input_stream(
        cfg,
        move |dados: &[T], _| {
            for quadro in dados.chunks(canais) {
                let _ = prod.push(<f32 as cpal::FromSample<T>>::from_sample_(quadro[0]));
            }
        },
        move |e| log(&le, format!("Erro na entrada: {e}")),
        None,
    )
    .map_err(|e| e.to_string())
}

fn stream_saida<T>(
    d: &cpal::Device,
    cfg: &StreamConfig,
    mut cons: rtrb::Consumer<f32>,
    rack: Arc<Mutex<Rack>>,
    l: Log,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let canais = cfg.channels as usize;
    let mut bloco: Vec<f32> = Vec::with_capacity(4096);
    let le = l.clone();
    d.build_output_stream(
        cfg,
        move |saida: &mut [T], _| {
            let n = saida.len() / canais;
            // Se a entrada acumulou atraso demais, descarta para manter a latência baixa.
            while cons.slots() > n * 4 {
                let _ = cons.pop();
            }
            bloco.clear();
            bloco.extend((0..n).map(|_| cons.pop().unwrap_or(0.0)));
            if let Ok(mut r) = rack.try_lock() {
                r.processar(&mut bloco);
            }
            for (quadro, v) in saida.chunks_mut(canais).zip(bloco.iter()) {
                quadro.iter_mut().for_each(|s| *s = <T as cpal::FromSample<f32>>::from_sample_(*v));
            }
        },
        move |e| log(&le, format!("Erro na saída: {e}")),
        None,
    )
    .map_err(|e| e.to_string())
}

pub fn salvar_wav(amostras: &[f32], fs: u32) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: fs, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create("gravacao.wav", spec).map_err(|e| e.to_string())?;
    for &s in amostras {
        w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}



