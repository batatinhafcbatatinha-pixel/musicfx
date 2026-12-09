import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import (Filtro, Sobreamostragem, rc_passa_altas, rc_passa_baixa,
                  saturacao_trilho, shelf_agudos, shelf_graves)


class BossBD2BluesDriver(Pedal):
    """BOSS BD-2 Blues Driver.

    Dois estágios de ganho com amp-ops DISCRETOS (pares de transistores),
    cada um com clipping por diodos depois do estágio -> resposta próxima à
    de um amp valvulado no limite. O pot GAIN é duplo (age nos dois
    estágios). Entre os estágios há passa-altas que tiram graves para o som
    não embolar; o TONE é um shelf de agudos ativo; LEVEL na saída.
    Responde bastante à palhetada: limpa com toque leve.
    """

    MARCA = "BOSS"
    MODELO = "BD-2"
    ANO = 1995
    DESCRICAO = "Overdrive azul que reage à palhetada como um amp valvulado. Brad Paisley."
    CONTROLES = (Controle("level", "LEVEL"), Controle("tone", "TONE"), Controle("gain", "GAIN"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("Boss BD-2 Blues Driver", sample_rate)
        self.level = 0.55
        self.tone = 0.5
        self.gain = 0.4
        self.intensidade = self.gain
        self.tipo = TipoPedal.OVERDRIVE
        self._os = Sobreamostragem(4)
        fs_os = sample_rate * self._os.fator
        self._hp_in = Filtro(*rc_passa_altas(20.0, sample_rate))
        self._hp1 = Filtro(*rc_passa_altas(120.0, fs_os))
        self._hp2 = Filtro(*rc_passa_altas(200.0, fs_os))
        self._lp1 = Filtro(*rc_passa_baixa(8000.0, fs_os))
        self._lp2 = Filtro(*rc_passa_baixa(5000.0, fs_os))
        self._corpo = Filtro(*shelf_graves(250.0, 4.0, sample_rate))
        self._tone = Filtro()
        self._tone_calc = None

    def set_gain(self, v):
        self.gain = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.gain

    def set_intensidade(self, v):
        self.set_gain(v)

    def set_tone(self, v):
        self.tone = float(np.clip(v, 0.0, 1.0))

    def set_level(self, v):
        self.level = float(np.clip(v, 0.0, 1.0))

    def _processar(self, x):
        if self._tone_calc != self.tone:
            self._tone.set_coef(*shelf_agudos(1800.0, -14.0 + 26.0 * self.tone, self.sample_rate))
            self._tone_calc = self.tone
        g = 1.0 + 60.0 * self.gain ** 2
        x = self._hp_in(x)
        s = self._os.subir(x)
        # Estágio 1: clipping assimétrico leve (diodos em série desiguais).
        s = self._lp1(self._hp1(s) * g)
        s = np.where(s > 0, 0.7 * np.tanh(s / 0.7), 0.9 * np.tanh(s / 0.9))
        # Estágio 2.
        s = self._lp2(self._hp2(s) * (1.0 + 8.0 * self.gain))
        s = saturacao_trilho(np.tanh(s), 3.5)
        s = self._os.descer(s)
        s = self._tone(self._corpo(s))
        return s * 1.4 * self.level ** 2
