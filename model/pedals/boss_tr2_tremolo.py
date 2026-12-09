import numpy as np

from .pedal import Controle, Pedal, TipoPedal


class BossTR2Tremolo(Pedal):
    """BOSS TR-2 Tremolo.

    LFO que controla um VCA. WAVE muda a forma de onda de triângulo
    (suave) até quase quadrada (picotado). RATE ~1 Hz a ~12 Hz.
    DEPTH até 100% de modulação.
    """

    MARCA = "BOSS"
    MODELO = "TR-2"
    ANO = 1997
    DESCRICAO = "Tremolo com controle de forma de onda, do vintage ao picotado."
    CONTROLES = (Controle("rate", "RATE"), Controle("wave", "WAVE"), Controle("depth", "DEPTH"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("Boss TR-2 Tremolo", sample_rate)
        self.rate = 0.4
        self.wave = 0.3
        self.depth = 0.6
        self.intensidade = self.depth
        self.tipo = TipoPedal.TREMOLO
        self._fase = 0.0

    def set_rate(self, v):
        self.rate = float(np.clip(v, 0.0, 1.0))

    def set_wave(self, v):
        self.wave = float(np.clip(v, 0.0, 1.0))

    def set_depth(self, v):
        self.depth = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.depth

    def set_intensidade(self, v):
        self.set_depth(v)

    def _processar(self, x):
        n = len(x)
        freq = 1.0 * 12.0 ** self.rate
        fases = (self._fase + np.arange(1, n + 1) * freq / self.sample_rate) % 1.0
        self._fase = float(fases[-1])
        tri = 1.0 - np.abs(2.0 * fases - 1.0) * 2.0  # -1..1
        k = 1.0 + 30.0 * self.wave ** 2  # quanto maior, mais quadrada
        onda = np.tanh(tri * k) / np.tanh(k)
        mod = 1.0 - self.depth * 0.5 * (1.0 + onda)
        return x * mod * (1.0 + 0.5 * self.depth)
