"""Controles físicos desenhados no terminal: knob, pedal de wah, fader,
footswitch e LED. Todos alteram o modelo diretamente e avisam o pai com
uma mensagem `Alterado`."""
from rich.style import Style
from rich.text import Text
from textual import events
from textual.message import Message
from textual.widget import Widget

# Ponteiro do knob: 270° de curso, de ~7h (mínimo) a ~5h (máximo).
_PONTEIROS = "↙←↖↑↗→↘"


def _ponteiro(v: float) -> str:
    return _PONTEIROS[round(max(0.0, min(1.0, v)) * (len(_PONTEIROS) - 1))]


class Alterado(Message):
    def __init__(self, equipamento, attr: str):
        super().__init__()
        self.equipamento = equipamento
        self.attr = attr


class _ControleArrastavel(Widget):
    """Base: roda do mouse, arrastar e teclado mudam um valor 0..1 ou uma
    opção de uma lista."""

    can_focus = True
    PASSO = 0.05

    BINDINGS = [
        ("up,k,plus,equals_sign", "girar(1)", "Girar +"),
        ("down,j,minus", "girar(-1)", "Girar -"),
        ("shift+up", "girar(0.2)", ""),
        ("shift+down", "girar(-0.2)", ""),
        ("right,l", "app.focus_next", ""),
        ("left,h", "app.focus_previous", ""),
    ]

    def __init__(self, equipamento, controle, skin, **kw):
        super().__init__(**kw)
        self.equipamento = equipamento
        self.controle = controle
        self.skin = skin
        self._arrasto = None

    # --- valor ---------------------------------------------------------------
    @property
    def valor(self):
        return self.equipamento.get_param(self.controle.attr)

    def _fracao(self) -> float:
        op = self.controle.opcoes
        if op:
            v = self.valor
            return op.index(v) / max(1, len(op) - 1) if v in op else 0.0
        return float(self.valor)

    def _definir_fracao(self, f: float):
        f = max(0.0, min(1.0, f))
        op = self.controle.opcoes
        novo = op[round(f * (len(op) - 1))] if op else f
        if novo != self.valor:
            self.equipamento.set_param(self.controle.attr, novo)
            self.refresh()
            self.post_message(Alterado(self.equipamento, self.controle.attr))

    def action_girar(self, passos: float):
        op = self.controle.opcoes
        if op:
            i = op.index(self.valor) if self.valor in op else 0
            i = max(0, min(len(op) - 1, i + (1 if passos > 0 else -1)))
            self._definir_fracao(i / max(1, len(op) - 1))
        else:
            self._definir_fracao(self._fracao() + passos * self.PASSO)

    # --- mouse ---------------------------------------------------------------
    def on_mouse_scroll_up(self, event: events.MouseScrollUp):
        event.stop()
        self.action_girar(1)

    def on_mouse_scroll_down(self, event: events.MouseScrollDown):
        event.stop()
        self.action_girar(-1)

    def on_mouse_down(self, event: events.MouseDown):
        self.focus()
        self.capture_mouse()
        self._arrasto = (event.screen_x, event.screen_y, self._fracao())

    def on_mouse_move(self, event: events.MouseMove):
        if self._arrasto is None:
            return
        x0, y0, f0 = self._arrasto
        delta = (event.screen_x - x0) * 0.02 + (y0 - event.screen_y) * 0.06
        self._definir_fracao(f0 + delta)

    def on_mouse_up(self, event: events.MouseUp):
        self._arrasto = None
        self.release_mouse()

    def on_focus(self):
        self.refresh()

    def on_blur(self):
        self.refresh()


class Knob(_ControleArrastavel):
    """Knob de 3 linhas com ponteiro, rótulo impresso e valor (0-10) quando
    está em foco. Knobs de modo mostram a posição selecionada."""

    DEFAULT_CSS = "Knob { height: 5; }"

    def __init__(self, equipamento, controle, skin, **kw):
        super().__init__(equipamento, controle, skin, **kw)
        self.styles.width = max(6, len(controle.rotulo) + 1)
        self.tooltip = controle.rotulo

    def render(self):
        s = self.skin
        w = self.size.width or 6
        corpo = Style(bgcolor=s.corpo)
        borda = Style(color=s.knob, bgcolor=s.corpo)
        cap = Style(color=s.ponteiro, bgcolor=s.knob, bold=True)
        if self.has_focus:
            cap = Style(color=s.foco, bgcolor=s.knob, bold=True)
        pad = (w - 5) // 2
        resto = w - 5 - pad
        t = Text()
        t.append(" " * pad + " ▄▄▄ " + " " * resto + "\n", corpo + borda)
        t.append(" " * pad, corpo)
        t.append("▐", borda)
        t.append(f" {_ponteiro(self._fracao())} ", cap)
        t.append("▌", borda)
        t.append(" " * resto + "\n", corpo)
        t.append(" " * pad + " ▀▀▀ " + " " * resto + "\n", corpo + borda)
        rot = Style(color=s.foco if self.has_focus else s.texto, bgcolor=s.corpo, bold=True)
        t.append(self.controle.rotulo.center(w)[:w] + "\n", rot)
        if self.controle.opcoes:
            info = str(self.valor).upper()
        elif self.has_focus:
            info = f"{self._fracao() * 10:.1f}"
        else:
            info = ""
        t.append(info.center(w)[:w], Style(color=s.texto, bgcolor=s.corpo, dim=not self.has_focus))
        return t


class Treadle(_ControleArrastavel):
    """Pedal de expressão (wah): borracha com frisos e a posição do pé.
    Calcanhar embaixo, ponta em cima, como visto de cima."""

    PASSO = 0.04
    DEFAULT_CSS = "Treadle { height: 11; width: 1fr; }"

    def on_mouse_down(self, event: events.MouseDown):
        # Clicar posiciona o pé direto naquele ponto do pedal.
        self.focus()
        self.capture_mouse()
        h = max(1, self.size.height - 1)
        self._definir_fracao(1.0 - event.y / h)
        self._arrasto = (event.screen_x, event.screen_y, self._fracao())

    def render(self):
        s = self.skin
        w = self.size.width or 18
        h = self.size.height or 11
        pos = round((1.0 - self._fracao()) * (h - 1))
        borracha = Style(color="#3a3a3a", bgcolor="#202020")
        logo = Style(color="#f2f2f2", bgcolor="#202020", italic=True, bold=True)
        marca = Style(color=s.foco if self.has_focus else "#d8d8d8", bgcolor="#202020", bold=True)
        t = Text()
        for i in range(h):
            meio = w - 4
            if i == h - 3:
                miolo = Text("cry baby".center(meio), logo)
            elif i % 2 == 0:
                miolo = Text(("▬" * (meio - 2)).center(meio), borracha)
            else:
                miolo = Text(" " * meio, borracha)
            seta = "▶" if i == pos else " "
            t.append(seta + " ", marca if i == pos else Style(bgcolor=s.corpo))
            t.append_text(miolo)
            t.append(" " + ("◀" if i == pos else " "), marca if i == pos else Style(bgcolor=s.corpo))
            if i < h - 1:
                t.append("\n")
        return t


class Fader(_ControleArrastavel):
    """Fader horizontal de rack (volume master)."""

    DEFAULT_CSS = "Fader { height: 1; width: 28; }"
    BINDINGS = [
        ("right,l,up", "girar(1)", "Mais"),
        ("left,h,down", "girar(-1)", "Menos"),
    ]

    def __init__(self, obter, definir, **kw):
        Widget.__init__(self, **kw)
        self._obter = obter
        self._definir = definir
        self._arrasto = None

    def _fracao(self):
        return float(self._obter())

    def _definir_fracao(self, f):
        self._definir(max(0.0, min(1.0, f)))
        self.refresh()

    def action_girar(self, passos):
        self._definir_fracao(self._fracao() + passos * self.PASSO)

    def on_mouse_down(self, event):
        self.focus()
        self.capture_mouse()
        self._definir_fracao((event.x - 1) / max(1, self.size.width - 6))
        self._arrasto = (event.screen_x, event.screen_y, self._fracao())

    def on_mouse_move(self, event):
        if self._arrasto is not None:
            self._definir_fracao((event.x - 1) / max(1, self.size.width - 6))

    def render(self):
        trilho = self.size.width - 6
        v = self._fracao()
        p = round(v * (trilho - 1))
        t = Text()
        t.append("▕", "#5a5348")
        t.append("━" * p, "#e8a33d")
        t.append("█", "bold #f3ead7" if self.has_focus else "#cfc6b4")
        t.append("─" * (trilho - 1 - p), "#5a5348")
        t.append("▏", "#5a5348")
        t.append(f"{round(v * 100):3d}", "#cfc6b4")
        return t


class Footswitch(Widget):
    """Área clicável que liga/desliga o equipamento. O desenho vem da skin."""

    class Pisado(Message):
        def __init__(self, equipamento):
            super().__init__()
            self.equipamento = equipamento

    def __init__(self, equipamento, desenho, **kw):
        super().__init__(**kw)
        self.equipamento = equipamento
        self._desenho = desenho
        self.tooltip = "Clique para ligar/desligar"

    def render(self):
        return self._desenho(self.size.width, self.size.height, self.equipamento.ativo)

    def on_click(self, event: events.Click):
        event.stop()
        self.equipamento.alternar()
        self.refresh()
        self.post_message(self.Pisado(self.equipamento))


class Led(Widget):
    DEFAULT_CSS = "Led { height: 1; width: 1fr; }"

    def __init__(self, equipamento, skin, rotulo="", **kw):
        super().__init__(**kw)
        self.equipamento = equipamento
        self.skin = skin
        self.rotulo = rotulo

    def render(self):
        s = self.skin
        t = Text(style=Style(bgcolor=s.corpo))
        if self.equipamento.ativo:
            t.append("●", Style(color=s.led, bgcolor=s.corpo, bold=True))
        else:
            t.append("●", Style(color="#3b1414", bgcolor=s.corpo))
        if self.rotulo:
            t.append(" " + self.rotulo, Style(color=s.texto, bgcolor=s.corpo, dim=True))
        return t
