<p align="center">
  <img src="https://img.shields.io/badge/Python-3.12-blue?logo=python&logoColor=white" />
  <img src="https://img.shields.io/badge/Rust-1.80%2B-orange?logo=rust&logoColor=white" />
  <img src="https://img.shields.io/badge/Audio-real--time-4a9" />
</p>

# musicfx

Simulador de pedais de guitarra em tempo real. Cada pedal é modelado a partir do esquema
do circuito original (estágios de ganho, clipping por diodos, tone stacks, BBD etc.) e desenhado
para ser reconhecido de longe como o modelo real.

![Pedalboard](assets/images/tela.png)

## Versões (branches)

| Branch | Stack | Interface |
|---|---|---|
| [`python`](../../tree/python) | Python + Textual + sounddevice | Terminal (TUI), pedais desenhados em texto/ANSI |
| [`rust`](../../tree/rust) | Rust + egui/eframe + cpal | Janela gráfica nativa, pedais desenhados em GUI |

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

## Como rodar

### Python (branch `python`)
```bash
python -m venv .venv
.venv\Scripts\activate        # Linux/macOS: source .venv/bin/activate
pip install -r requirements.txt
python main.py
```

### Rust (branch `rust`)
```bash
git checkout rust
cargo run --release
```

## Controles

| Ação | Como |
|---|---|
| Girar knob | roda do mouse / arrastar (GUI) ou ↑/↓ com foco (TUI) |
| Ligar/desligar pedal | clicar no footswitch, ou Espaço |
| Mudar o pedal de lugar na cadeia | `<` / `>` |
| Áudio on/off | botão POWER / F5 |
| Gravar / parar | REC / F6 / F7 (salva `gravacao.wav`) |
| Telas | Board · Catálogo · Log |

O estado (knobs, pedais ligados, ordem e dispositivos) é salvo localmente (`data/`).
