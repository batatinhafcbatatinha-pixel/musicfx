import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import (Filtro, Sobreamostragem, rc_passa_altas, rc_passa_baixa,
                  saturacao_trilho, shelf_agudos)


class IbanezTS808(Pedal):
    """Ibanez TS808 Tube Screamer (JRC4558).

    1. Buffer de entrada (Q1) - passa-altas ~16 Hz.
    2. Estágio de clipping: amp-op não-inversor com o par de 1N914 NA
       REALIMENTAÇÃO -> clipping suave. Só o que passa pelo ramo
       R4 4k7 + C3 0,047u (passa-altas ~720 Hz) é amplificado:
       Av = 1 + (51k + DRIVE 500k) / 4k7, de ~12 dB a ~41 dB.
       C4 51p em paralelo com a realimentação corta os agudos do ganho.
       Os graves abaixo de 720 Hz passam com ganho unitário -> "mid hump".
    3. Tone: passa-baixa R7 1k / C5 0,22u (~723 Hz) + controle ativo de
       agudos (shelf), seguido de LEVEL (100kA) e buffer de saída (Q2).
    """

    MARCA = "Ibanez"
    MODELO = "TS808 Tube Screamer"
    ANO = 1979
    DESCRICAO = "O overdrive verde de médios gordos. Stevie Ray Vaughan, John Mayer."
    CONTROLES = (Controle("drive", "DRIVE"), Controle("tone", "TONE"), Controle("level", "LEVEL"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("Ibanez TS808 Tube Screamer", sample_rate)
        self.drive = 0.5
        self.tone = 0.5
        self.level = 0.6
        self.intensidade = self.drive
        self.tipo = TipoPedal.OVERDRIVE
        self._os = Sobreamostragem(4)
        fs_os = sample_rate * self._os.fator
        self._hp_in = Filtro(*rc_passa_altas(16.0, sample_rate))
        self._hp_ramo = Filtro(*rc_passa_altas(1.0 / (2 * np.pi * 4.7e3 * 0.047e-6), fs_os))
        self._lp_fb = Filtro()
        self._lp_tone = Filtro(*rc_passa_baixa(723.0, sample_rate))
        self._shelf = Filtro()
        self._calc = None

    def set_drive(self, v):
        self.drive = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.drive

    def set_intensidade(self, v):
        self.set_drive(v)

    def set_tone(self, v):
        self.tone = float(np.clip(v, 0.0, 1.0))

    def set_level(self, v):
        self.level = float(np.clip(v, 0.0, 1.0))

    def _atualizar(self):
        chave = (self.drive, self.tone)
        if chave == self._calc:
            return
        rf = 51e3 + 500e3 * self.drive ** 2  # pot log (curva A)
        self._ganho = rf / 4.7e3
        self._lp_fb.set_coef(*rc_passa_baixa(1.0 / (2 * np.pi * rf * 51e-12), self.sample_rate * self._os.fator))
        self._shelf.set_coef(*shelf_agudos(1500.0, -12.0 + 22.0 * self.tone, self.sample_rate))
        self._calc = chave

    def _processar(self, x):
        self._atualizar()
        x = self._hp_in(x)
        s = self._os.subir(x)
        ramo = self._lp_fb(self._hp_ramo(s) * self._ganho)
        # Diodos na realimentação: o ganho cai para ~1 acima de ~0,6 V.
        ramo = 0.55 * np.arcsinh(ramo / 0.55 * 1.6) / 1.6
        s = saturacao_trilho(s + ramo, 4.0)
        s = self._os.descer(s)
        s = self._shelf(self._lp_tone(s) * 0.5 + s * 0.5)
        return s * 1.8 * self.level ** 2
