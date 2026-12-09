"""Gabinete de um pedal ou amp, montado conforme o layout da skin."""
from rich.style import Style
from rich.text import Text
from textual.binding import Binding
from textual.containers import Horizontal, Vertical
from textual.message import Message
from textual.widgets import Static

from .skins import (desenho_boss, desenho_rocker, desenho_stomp, desenho_ts,
                    skin_de, tampa_redonda)
from .widgets.controles import Footswitch, Knob, Led, Treadle


class _Faixa(Static):
    """Linha de serigrafia: sempre com o fundo do gabinete."""

    def __init__(self, conteudo, skin, **kw):
        super().__init__(conteudo, **kw)
        self.styles.background = skin.corpo
        self.styles.color = skin.texto
        self.styles.width = "100%"
        self.styles.height = "auto"
        self.styles.text_align = "center"


class PedalCase(Vertical):
    """Um equipamento no pedalboard. Teclas valem quando um knob dele está
    em foco: espaço pisa no footswitch, < e > mudam a posição na cadeia."""

    BINDINGS = [
        Binding("space,enter", "pisar", "Liga/desliga"),
        Binding("less_than_sign,comma", "mover(-1)", "Mover ←"),
        Binding("greater_than_sign,full_stop", "mover(1)", "Mover →"),
    ]

    class Mover(Message):
        def __init__(self, case, delta):
            super().__init__()
            self.case = case
            self.delta = delta

    def __init__(self, equipamento, **kw):
        super().__init__(**kw)
        self.equipamento = equipamento
        self.skin = skin_de(equipamento)
        self.add_class(f"layout-{self.skin.layout}")
        if self.skin.largura:
            self.styles.width = self.skin.largura
        if self.skin.layout != "round":
            self.styles.background = self.skin.corpo

    # --- montagem ------------------------------------------------------------
    def _knobs(self, controles=None):
        controles = self.equipamento.controles() if controles is None else controles
        return Horizontal(*(Knob(self.equipamento, c, self.skin) for c in controles), classes="knobs")

    def compose(self):
        s = self.skin
        eq = self.equipamento
        match s.layout:
            case "boss":
                yield Led(eq, s, "CHECK", classes="led")
                yield self._knobs()
                yield Static(Text("▁" * (s.largura), Style(color=_escurecer(s.corpo), bgcolor=s.corpo)),
                             classes="dobradica")
                nome, modelo = s.nome_boss
                yield _Faixa(f"[bold]{nome}[/]  {modelo}", s, classes="nome-boss")
                yield Footswitch(eq, desenho_boss(s), classes="pad-boss")
            case "ts":
                yield Led(eq, s, "", classes="led")
                knobs = eq.controles()
                # TS808: DRIVE à esquerda, LEVEL à direita, TONE menor no meio.
                yield self._knobs((knobs[0], knobs[2]))
                yield self._knobs((knobs[1],))
                for linha in s.arte:
                    yield _Faixa(linha, s)
                yield Footswitch(eq, desenho_ts(s), classes="chapa-ts")
            case "round":
                yield Static(tampa_redonda(s.largura, 3, s.corpo, topo=True), classes="tampa")
                with Vertical(classes="rosto"):
                    yield self._knobs()          # olhos
                    yield Led(eq, s, "", classes="led led-centro")
                    yield Footswitch(eq, desenho_stomp(s), classes="switch")  # nariz
                    for linha in s.arte:             # boca
                        yield _Faixa(linha, s)
                    yield _Faixa(s.rodape, s)
                yield Static(tampa_redonda(s.largura, 3, s.corpo, topo=False), classes="tampa")
            case "wah":
                yield _Faixa(s.rodape, s, classes="topo-wah")
                yield Treadle(eq, eq.controles()[0], s)
                yield Footswitch(eq, desenho_stomp(s), classes="switch")
                yield Led(eq, s, "TOE SWITCH", classes="led")
            case _:
                yield Led(eq, s, "", classes="led")
                yield self._knobs()
                for linha in s.arte:
                    yield _Faixa(linha, s)
                yield Footswitch(eq, desenho_stomp(s), classes="switch")
                yield _Faixa(s.rodape, s, classes="rodape")

    # --- estado --------------------------------------------------------------
    def atualizar(self):
        for w in self.query(Led):
            w.refresh()
        for w in self.query(Footswitch):
            w.refresh()
        self.set_class(self.equipamento.ativo, "ligado")

    def on_mount(self):
        for r in self.query(".rosto"):
            r.styles.background = self.skin.corpo
        self.atualizar()

    def on_footswitch_pisado(self, event: Footswitch.Pisado):
        self.atualizar()

    def action_pisar(self):
        self.equipamento.alternar()
        self.atualizar()
        self.post_message(Footswitch.Pisado(self.equipamento))

    def action_mover(self, delta: int):
        self.post_message(self.Mover(self, delta))


class AmpHead(Vertical):
    """Cabeçote Marshall: tolex preto, logo branco e painel dourado."""

    BINDINGS = [Binding("space,enter", "pisar", "Liga/desliga")]

    def __init__(self, amp, **kw):
        super().__init__(**kw)
        self.equipamento = amp
        self.skin = skin_de(amp)

    def compose(self):
        s = self.skin
        yield Static("[bold italic #f4efe2]Marshall[/]", classes="logo-amp")
        with Horizontal(classes="painel"):
            yield Static(f"[bold]SUPER LEAD[/]\n[{s.texto}]MODEL 1959 · 100W[/]", classes="modelo-amp")
            yield Horizontal(*(Knob(self.equipamento, c, s) for c in self.equipamento.controles()),
                             classes="knobs")
            yield Footswitch(self.equipamento, desenho_rocker(s), classes="power-amp")
        yield Static("", classes="grade")

    def atualizar(self):
        for w in self.query(Footswitch):
            w.refresh()
        self.set_class(self.equipamento.ativo, "ligado")

    def on_mount(self):
        self.atualizar()

    def on_footswitch_pisado(self, event):
        self.atualizar()

    def action_pisar(self):
        self.equipamento.alternar()
        self.atualizar()
        self.post_message(Footswitch.Pisado(self.equipamento))


def _escurecer(cor: str, f: float = 0.7) -> str:
    cor = cor.lstrip("#")
    r, g, b = (int(cor[i:i + 2], 16) for i in (0, 2, 4))
    return "#%02x%02x%02x" % (int(r * f), int(g * f), int(b * f))
