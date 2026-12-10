<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.80%2B-orange?logo=rust&logoColor=white" />
  <img src="https://img.shields.io/badge/GUI-egui%2Feframe-5967FF" />
  <img src="https://img.shields.io/badge/Audio-cpal-4a9" />
</p>

# musicfx

Simulador de pedais de guitarra em tempo real. Cada pedal é modelado a partir do esquema
do circuito original (estágios de ganho, clipping por diodos, tone stacks, BBD etc.) e desenhado
para ser reconhecido de longe como o modelo real: cor do gabinete, posição dos knobs, serigrafia e
tipo de footswitch.

![Pedalboard](assets/images/tela.png)

> Branches: **`python`** (Python + Textual, terminal) e **`rust`** (esta, Rust + egui/eframe + cpal, interface gráfica).

## Equipamentos

| Pedal | Tipo | Controles |
|---|---|---|
| Dunlop Cry Baby GCB-95 | Wah | PEDAL |
| MXR Dyna Comp | Compressor | OUTPUT, SENSITIVITY |
| Dallas Arbiter Fuzz Face | Fuzz (germânio) | VOLUME, FUZZ |
| Electro-Harmonix Big Muff Pi | Fuzz | VOLUME, TONE, SUSTAIN |
| Klon Centaur | Overdrive | GAIN, TREBLE, OUTPUT |
| Ibanez TS808 Tube Screamer | Overdrive | DRIVE, TONE, LEVEL |
| BOSS BD-2 Blues Driver | Overdrive | LEVEL, TONE, GAIN |
| BOSS DS-1 Distortion | Distorção | LEVEL, TONE, DIST |
| ProCo RAT | Distorção | DISTORTION, FILTER, VOLUME |
| BOSS NS-2 Noise Suppressor | Noise gate | THRES, DECAY, MODE |
| MXR Phase 90 | Phaser | SPEED |
| BOSS CE-5 Chorus Ensemble | Chorus | E.LEVEL, RATE, DEPTH, LOW, HIGH |
| BOSS TR-2 Tremolo | Tremolo | RATE, WAVE, DEPTH |
| BOSS DD-3 Digital Delay | Delay | E.LEVEL, F.BACK, D.TIME, MODE |
| BOSS RV-6 Reverb | Reverb | E.LEVEL, TONE, TIME, MODE |
| Marshall Super Lead 1959 (Plexi) | Amp | PRESENCE, BASS, MIDDLE, TREBLE, LOUDNESS, INPUT |

## Rodando

```bash
cargo run --release
```

Escolha os dispositivos de entrada/saída nos seletores `IN`/`OUT` no topo e ligue o áudio no botão **AUDIO ON**.

## Controles

| Ação | Como |
|---|---|
| Girar knob | roda do mouse sobre o knob, ou ↑/↓ com o knob em foco (Shift = passo maior) |
| Ligar/desligar pedal | clicar no footswitch, ou Espaço com um knob do pedal em foco |
| Mudar o pedal de lugar na cadeia | `<` / `>` |
| Áudio on/off | botão POWER ou `F5` |
| Gravar / parar | REC ou `F6` / `F7` (salva `gravacao.wav`) |
| Telas | `F1` board · `F2` catálogo (escolher pedais do board) · `F3` log |
| Sair (salva o estado) | `Ctrl+Q` |

O estado (knobs, pedais ligados, ordem e dispositivos) fica em `data/estado.json`.

