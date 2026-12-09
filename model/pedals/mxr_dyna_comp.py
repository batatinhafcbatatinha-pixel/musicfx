import numpy as np

from .pedal import Controle, Pedal, TipoPedal
from .dsp import coef_tempo, saturacao_trilho


class MXRDynaComp(Pedal):
    """MXR Dyna Comp (CA3080).

    Compressor feed-forward: um OTA CA3080 é o elemento de ganho, controlado
    por um retificador + capacitor (ataque ~5 ms, release ~300 ms).
    SENSITIVITY define o ganho antes do OTA (quanto comprime);
    OUTPUT é o volume de saída. Razão alta, quase um limitador, com o famoso
    "squash" e ataque meio lento que deixa passar um pouco do transiente.
    """

    MARCA = "MXR"
    MODELO = "Dyna Comp"
    ANO = 1972
    DESCRICAO = "O compressor vermelho do country e do funk. Mark Knopfler, Nile Rodgers."
    CONTROLES = (Controle("output", "OUTPUT"), Controle("sensitivity", "SENSITIVITY"))

    def __init__(self, sample_rate: int = 44100):
        super().__init__("MXR Dyna Comp", sample_rate)
        self.output = 0.5
        self.sensitivity = 0.5
        self.intensidade = self.sensitivity
        self.tipo = TipoPedal.COMPRESSOR
        self._env = 0.0

    def set_sensitivity(self, v):
        self.sensitivity = float(np.clip(v, 0.0, 1.0))
        self.intensidade = self.sensitivity

    def set_intensidade(self, v):
        self.set_sensitivity(v)

    def set_output(self, v):
        self.output = float(np.clip(v, 0.0, 1.0))

    def _processar(self, x):
        fs = self.sample_rate
        ca, cr = coef_tempo(5.0, fs), coef_tempo(300.0, fs)
        ganho_in = 1.0 + 30.0 * self.sensitivity ** 2
        s = x * ganho_in
        env = self._env
        envs = np.empty(len(s))
        for i, v in enumerate(np.abs(s).tolist()):
            env += (ca if v > env else cr) * (v - env)
            envs[i] = env
        self._env = env
        limiar = 0.08
        ganho = np.where(envs > limiar, (limiar / np.maximum(envs, 1e-9)) ** 0.85, 1.0)
        s = saturacao_trilho(s * ganho, 1.2)  # OTA satura de leve
        return s * 3.0 * self.output ** 2
