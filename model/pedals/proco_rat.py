import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import (DIODO_1N914, Filtro, Sobreamostragem, analogico_para_digital,
                  clipper_diodos, rc_passa_altas, rc_passa_baixa, saturacao_trilho)


class ProCoRAT(Pedal):
    """ProCo RAT (LM308). Valores da análise da ElectroSmash.

    1. Amp-op LM308 não-inversor: Av = 1 + (DIST 100kA) / (47Ω || 560Ω com
       capacitores 2,2u / 4,7u) -> até ~67 dB, com passa-altas em ~60 Hz e
       ~1,5 kHz. O produto ganho-banda do LM308 (~700 kHz com 30 pF) corta os
       agudos cada vez mais cedo quanto maior o ganho: o "rosnado" do RAT.
    2. Clipping DURO: par de 1N914 ao terra depois de R 1k.
    3. FILTER: passa-baixa R 1k5 + pot 100k / C 3,3n -> de ~32 kHz a ~475 Hz
       (girar o FILTER para a direita escurece o som).
    4. VOLUME + buffer JFET.
    """

    MARCA = "ProCo"
    MODELO = "RAT"
    ANO = 1978
    DESCRICAO = "A distorção preta com o FILTER invertido. Jeff Beck, Thom Yorke, Kurt Cobain."
    CONTROLES = (Controle("distortion", "DISTORTION"), Controle("filter", "FILTER"), Controle("volume", "VOLUME"))

    _GBW = 700e3

    def __init__(self, sample_rate: int = 44100):
        super().__init__("ProCo RAT", sample_rate)
        self.distortion = 0.5
        self.filter = 0.4
        self.volume = 0.5
        self.intensidade = self.distortion
        self.tipo = TipoPedal.DISTORTION
        self._os = Sobreamostragem(4)
        self._fs_os = sample_rate * self._os.fator
        self._hp_in = Filtro(*rc_passa_altas(1.0 / (2 * np.pi * 1e6 * 22e-9), sample_rate))
        self._opamp = Filtro()
        self._gbw = Filtro()
        self._filtro = Filtro()
        self._calc = None

    def set_distortion(self, v):
        self.distortion = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.distortion

    def set_intensidade(self, v):
        self.set_distortion(v)

    def set_filter(self, v):
        self.filter = float(np.clip(v, 0.0, 1.0))

    def set_volume(self, v):
        self.volume = float(np.clip(v, 0.0, 1.0))

    def _atualizar(self):
        chave = (self.distortion, self.filter)
        if chave == self._calc:
            return
        rd = 100e3 * self.distortion ** 2 + 50.0
        # Dois ramos RC ao terra: 560Ω+4,7u (~60 Hz) e 47Ω+2,2u (~1,5 kHz).
        t1, t2 = 560 * 4.7e-6, 47 * 2.2e-6
        # Av(s) = 1 + rd*s*C1/(1+s*t1) + rd*s*C2/(1+s*t2)
        c1, c2 = 4.7e-6, 2.2e-6
        num = np.polyadd(np.polymul([t1, 1], [t2, 1]),
                         np.polyadd(np.polymul([rd * c1, 0], [t2, 1]), np.polymul([rd * c2, 0], [t1, 1])))
        den = np.polymul([t1, 1], [t2, 1])
        self._opamp.set_coef(*analogico_para_digital(num, den, self._fs_os))
        av = 1.0 + rd / (560 * 47 / (560 + 47))
        fc = min(self._GBW / av, 0.4 * self._fs_os)
        self._gbw.set_coef(*rc_passa_baixa(fc, self._fs_os))
        r = 1.5e3 + 100e3 * self.filter
        self._filtro.set_coef(*rc_passa_baixa(1.0 / (2 * np.pi * r * 3.3e-9), self.sample_rate))
        self._calc = chave

    def _processar(self, x):
        self._atualizar()
        x = self._hp_in(x)
        s = self._os.subir(x)
        s = saturacao_trilho(self._gbw(self._opamp(s)), 4.0)
        s = clipper_diodos(s, 1e3, DIODO_1N914)
        s = self._os.descer(s)
        s = self._filtro(s)
        return s * 3.0 * self.volume ** 2
