import numpy as np
from scipy.signal import lfilter

from .pedal import Controle, Pedal, TipoPedal


class MXRPhase90(Pedal):
    """MXR Phase 90 (versão "script").

    Quatro estágios all-pass de 1ª ordem com JFETs (2N5952) como resistores
    variáveis, modulados por um LFO; a saída soma o sinal seco e o defasado
    em partes iguais -> dois notches que varrem o espectro. A versão script
    não tem a realimentação (R28) da versão "block", soando mais suave.
    SPEED: ~0,1 Hz a ~10 Hz. A frequência dos all-pass varre de ~200 Hz a
    ~2 kHz, com a curva exponencial dos JFETs.
    """

    MARCA = "MXR"
    MODELO = "Phase 90"
    ANO = 1974
    DESCRICAO = "O phaser laranja de um knob só. Eddie Van Halen, Jimmy Page."
    CONTROLES = (Controle("speed", "SPEED"),)

    _SUB = 16  # amostras por atualização dos coeficientes

    def __init__(self, sample_rate: int = 44100):
        super().__init__("MXR Phase 90", sample_rate)
        self.speed = 0.35
        self.intensidade = self.speed
        self.tipo = TipoPedal.PHASER
        self._fase = 0.0
        self._z = [np.zeros(1) for _ in range(4)]

    def set_speed(self, v):
        self.speed = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.speed

    def set_intensidade(self, v):
        self.set_speed(v)

    def _processar(self, x):
        fs = self.sample_rate
        rate = 0.1 * 100.0 ** self.speed
        out = np.empty_like(x)
        for i in range(0, len(x), self._SUB):
            bloco = x[i:i + self._SUB]
            self._fase = (self._fase + rate * len(bloco) / fs) % 1.0
            lfo = 1.0 - abs(2.0 * self._fase - 1.0)  # triângulo 0..1
            fc = 200.0 * 10.0 ** (lfo ** 1.3)
            t = np.tan(np.pi * fc / fs)
            a = (t - 1.0) / (t + 1.0)
            y = bloco
            for k in range(4):
                y, self._z[k] = lfilter([a, 1.0], [1.0, a], y, zi=self._z[k])
            out[i:i + len(bloco)] = y
        return 0.5 * (x + out) * 1.4
