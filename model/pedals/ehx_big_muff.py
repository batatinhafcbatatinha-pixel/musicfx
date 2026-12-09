import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import (DIODO_1N914, Filtro, Sobreamostragem, clipper_diodos,
                  rc_passa_altas, rc_passa_baixa, saturacao_trilho)


class EHXBigMuff(Pedal):
    """Electro-Harmonix Big Muff Pi (NYC).

    Quatro estágios a transistor em emissor comum:
    1. Booster de entrada (~+25 dB).
    2. e 3. Dois estágios de clipping idênticos, cada um com um par de 1N914
       na realimentação coletor-base (clipping suave mas muito empilhado) e
       um passa-altas de acoplamento. O SUSTAIN (100kB) ajusta o sinal que
       entra no primeiro estágio.
    4. Tone stack passivo: passa-baixa R8 39k / C8 10n (~408 Hz) e passa-altas
       C9 4n / R5 22k (~1,8 kHz) misturados pelo pot TONE -> scoop ~1 kHz.
    5. Booster de recuperação + VOLUME.
    """

    MARCA = "Electro-Harmonix"
    MODELO = "Big Muff Pi"
    ANO = 1969
    DESCRICAO = "Fuzz de sustain infinito. David Gilmour, Billy Corgan, Jack White."
    CONTROLES = (Controle("volume", "VOLUME"), Controle("tone", "TONE"), Controle("sustain", "SUSTAIN"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("Electro-Harmonix Big Muff Pi", sample_rate)
        self.volume = 0.5
        self.tone = 0.5
        self.sustain = 0.6
        self.intensidade = self.sustain
        self.tipo = TipoPedal.FUZZ
        self._os = Sobreamostragem(4)
        fs_os = sample_rate * self._os.fator
        self._hp_in = Filtro(*rc_passa_altas(30.0, sample_rate))
        self._hp1 = Filtro(*rc_passa_altas(80.0, fs_os))
        self._hp2 = Filtro(*rc_passa_altas(80.0, fs_os))
        self._lp1 = Filtro(*rc_passa_baixa(4500.0, fs_os))
        self._lp2 = Filtro(*rc_passa_baixa(4500.0, fs_os))
        self._tone_lp = Filtro(*rc_passa_baixa(408.0, sample_rate))
        self._tone_hp = Filtro(*rc_passa_altas(1800.0, sample_rate))

    def set_sustain(self, v):
        self.sustain = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.sustain

    def set_intensidade(self, v):
        self.set_sustain(v)

    def set_tone(self, v):
        self.tone = float(np.clip(v, 0.0, 1.0))

    def set_volume(self, v):
        self.volume = float(np.clip(v, 0.0, 1.0))

    def _estagio(self, s, hp, lp, ganho):
        s = hp(s) * ganho
        s = clipper_diodos(s, 10e3, DIODO_1N914) * 1.4
        return lp(saturacao_trilho(s, 4.0))

    def _processar(self, x):
        x = self._hp_in(x) * 18.0
        s = self._os.subir(x * (0.05 + 0.95 * self.sustain ** 1.5))
        s = self._estagio(s, self._hp1, self._lp1, 30.0)
        s = self._estagio(s, self._hp2, self._lp2, 30.0)
        s = self._os.descer(s)
        t = self.tone
        s = (1.0 - t) * self._tone_lp(s) + t * self._tone_hp(s) * 1.6
        return s * 3.5 * self.volume ** 2
