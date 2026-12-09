import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import Filtro, Sobreamostragem, rc_passa_altas, rc_passa_baixa


class DallasFuzzFace(Pedal):
    """Dallas Arbiter Fuzz Face (germânio, AC128 / NKT275).

    Dois transistores em cascata com realimentação série-paralelo (R 100k
    do emissor de Q2 para a base de Q1). O pot FUZZ (1k) desacopla o emissor
    de Q2: com FUZZ no máximo o ganho total passa de ~60 dB.

    - Clipping ASSIMÉTRICO: Q2 satura de um lado (Vce ~ 0) e corta do outro,
      com bias perto de -4,5 V num trilho de 9 V. Germânio -> joelho macio.
    - A impedância de entrada baixa (~10 kΩ) faz o pedal "limpar" quando o
      volume da guitarra baixa (modelado pelo nível de entrada).
    - C 2,2u na entrada e 10n na saída; LP natural ~6 kHz pela capacitância
      Miller dos transistores.
    """

    MARCA = "Dallas Arbiter"
    MODELO = "Fuzz Face"
    ANO = 1966
    DESCRICAO = "O fuzz redondo de germânio. Jimi Hendrix, Eric Johnson."
    CONTROLES = (Controle("volume", "VOLUME"), Controle("fuzz", "FUZZ"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("Dallas Arbiter Fuzz Face", sample_rate)
        self.volume = 0.5
        self.fuzz = 0.7
        self.intensidade = self.fuzz
        self.tipo = TipoPedal.FUZZ
        self._os = Sobreamostragem(4)
        fs_os = sample_rate * self._os.fator
        self._hp_in = Filtro(*rc_passa_altas(1.0 / (2 * np.pi * 10e3 * 2.2e-6), sample_rate))
        self._lp_miller = Filtro(*rc_passa_baixa(6000.0, fs_os))
        self._hp_out = Filtro(*rc_passa_altas(1.0 / (2 * np.pi * 500e3 * 10e-9), sample_rate))

    def set_fuzz(self, v):
        self.fuzz = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.fuzz

    def set_intensidade(self, v):
        self.set_fuzz(v)

    def set_volume(self, v):
        self.volume = float(np.clip(v, 0.0, 1.0))

    def _processar(self, x):
        x = self._hp_in(x)
        ganho = 4.0 + 900.0 * self.fuzz ** 2
        s = self._os.subir(x) * ganho
        # Q2: lado positivo satura cedo (Vce sat), negativo corta mais tarde.
        pos = 2.2 * np.tanh(np.maximum(s, 0.0) / 2.2)
        neg = 4.0 * np.tanh(np.minimum(s, 0.0) / 4.0)
        s = self._lp_miller(pos + neg)
        s = self._os.descer(s)
        s = self._hp_out(s)  # remove o DC gerado pela assimetria
        return s * 0.4 * self.volume ** 2
