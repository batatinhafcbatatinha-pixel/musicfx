import sys
from collections import deque
from time import monotonic

from rich.style import Style
from rich.text import Text
from textual import on
from textual.app import App as TextualApp
from textual.binding import Binding
from textual.containers import Grid, Horizontal, Vertical, VerticalScroll
from textual.screen import Screen
from textual.widget import Widget
from textual.widgets import Footer, ListItem, ListView, RichLog, Select, Static

from model import Init

from .pedal_case import AmpHead, PedalCase
from .skins import FUNDO_BOARD, skin_de
from .widgets.controles import Alterado, Fader, Footswitch


# --- captura de print() (inclusive da thread de áudio) ---------------------

class CapturaLog:
    def __init__(self):
        self.linhas = deque(maxlen=2000)
        self.novas = deque()
        self._original = sys.stdout

    def write(self, texto):
        if texto.strip():
            self.linhas.append(texto.rstrip())
            self.novas.append(texto.rstrip())

    def flush(self):
        pass

    def restaurar(self):
        sys.stdout = self._original


# --- topo: rack com dispositivos, master, power e gravação -----------------

class PowerSwitch(Widget):
    """Chave geral do áudio, com lâmpada âmbar."""

    can_focus = True
    BINDINGS = [Binding("space,enter", "alternar", "Áudio on/off")]
    DEFAULT_CSS = "PowerSwitch { width: 12; height: 3; }"

    def __init__(self, **kw):
        super().__init__(**kw)
        self.ligado = False
        self.tooltip = "Liga/desliga o áudio (F5)"

    def render(self):
        lamp = "#ffb000" if self.ligado else "#3d2c0c"
        borda = "#f3ead7" if self.has_focus else "#6b6255"
        t = Text()
        t.append("┌──────────┐\n", borda)
        t.append("│", borda)
        t.append(" ● ", Style(color=lamp, bold=True))
        t.append("POWER  " if not self.ligado else "POWER  ", Style(color="#e8dcc0", bold=True))
        t.append("│\n", borda)
        t.append("└──────────┘", borda)
        return t

    def on_click(self):
        self.action_alternar()

    def action_alternar(self):
        self.app.alternar_audio()


class Gravador(Widget):
    """REC / pausa / parar, com cronômetro."""

    can_focus = True
    BINDINGS = [Binding("space,enter", "gravar", "Gravar/pausar"), Binding("s", "parar", "Parar gravação")]
    DEFAULT_CSS = "Gravador { width: 24; height: 3; }"

    def __init__(self, **kw):
        super().__init__(**kw)
        self.tempo = 0.0
        self._inicio = None
        self.tooltip = "Clique: gravar/pausar · botão direito: parar e salvar (F6/F7)"

    def on_mount(self):
        self.set_interval(0.25, self.refresh)

    def _segundos(self):
        return self.tempo + (monotonic() - self._inicio if self._inicio else 0.0)

    def render(self):
        audio = self.app.audio
        borda = "#f3ead7" if self.has_focus else "#6b6255"
        piscando = int(monotonic() * 2) % 2 == 0
        if audio.gravando:
            dot = Style(color="#ff2a1a" if piscando else "#5a1410", bold=True)
            estado = "REC  "
        elif audio.gravacao_ativa():
            dot = Style(color="#ff2a1a")
            estado = "PAUSE"
        else:
            dot = Style(color="#5a1410")
            estado = "REC  "
        s = int(self._segundos())
        t = Text()
        t.append("┌──────────────────────┐\n", borda)
        t.append("│", borda)
        t.append(" ● ", dot)
        t.append(estado, Style(color="#e8dcc0", bold=True))
        t.append(f"   {s // 60:02d}:{s % 60:02d}   ", Style(color="#ffb000"))
        t.append("   │\n", borda)
        t.append("└──────────────────────┘", borda)
        return t

    def on_click(self, event):
        if event.button == 3:
            self.action_parar()
        else:
            self.action_gravar()

    def action_gravar(self):
        audio = self.app.audio
        if audio.gravando:
            audio.pausar_gravacao()
            self.tempo = self._segundos()
            self._inicio = None
            self.notify("Gravação pausada.")
        elif audio.iniciar_gravacao():
            self._inicio = monotonic()
            self.notify("Gravando… (F7 para parar e salvar)")
        self.refresh()

    def action_parar(self):
        audio = self.app.audio
        if audio.gravacao_ativa():
            audio.parar_gravacao()
            self.tempo, self._inicio = 0.0, None
            self.notify("Gravação salva em gravacao.wav")
        self.refresh()


class CadeiaSinal(Static):
    """Linha do sinal: GTR ── pedais ── AMP, acesa onde o efeito está ligado."""

    def atualizar(self, pedais, amps):
        t = Text()
        t.append(" GTR ", Style(color="#e8dcc0", bold=True))
        for eq in list(pedais) + list(amps):
            s = skin_de(eq)
            t.append("──", "#5a5348")
            if eq.ativo:
                fg = "#111111" if _claro(s.corpo) else "#f6f6f6"
                t.append(f" {s.sigla} ", Style(color=fg, bgcolor=s.corpo, bold=True))
            else:
                t.append(f" {s.sigla} ", Style(color="#6b6255"))
        t.append("──", "#5a5348")
        t.append("▶ OUT", Style(color="#e8dcc0", bold=True))
        self.update(t)


def _claro(cor):
    cor = cor.lstrip("#")
    r, g, b = (int(cor[i:i + 2], 16) for i in (0, 2, 4))
    return 0.299 * r + 0.587 * g + 0.114 * b > 140


# --- telas -----------------------------------------------------------------

class BoardScreen(Screen):
    """O pedalboard."""

    BINDINGS = [
        Binding("f5", "app.alternar_audio", "Áudio"),
        Binding("f6", "gravar", "REC"),
        Binding("f7", "parar_gravacao", "Parar REC"),
    ]

    def compose(self):
        with Horizontal(id="rack"):
            yield Static("[bold #f3ead7]musicfx[/]\n[#8a7f6d]guitar rig[/]", id="marca")
            with Vertical(classes="campo"):
                yield Static("INPUT", classes="rotulo")
                yield Select([], id="entrada", prompt="escolha a entrada", compact=True)
            with Vertical(classes="campo"):
                yield Static("OUTPUT", classes="rotulo")
                yield Select([], id="saida", prompt="escolha a saída", compact=True)
            with Vertical(classes="campo master"):
                yield Static("MASTER", classes="rotulo")
                yield Fader(self.app.audio.get_volume, self.app.audio.set_volume, id="master")
            yield PowerSwitch(id="power")
            yield Gravador(id="gravador")
        yield CadeiaSinal(id="cadeia")
        with VerticalScroll(id="board"):
            with Grid(id="pedais"):
                for pedal in self.app.pedais_no_board():
                    yield PedalCase(pedal)
            for amp in self.app.audio.get_amps():
                yield AmpHead(amp, id="amp")
        yield Footer()

    def on_mount(self):
        dispositivos = self.app.audio.listar_dispositivos_audio()
        ent, sai = self.query_one("#entrada", Select), self.query_one("#saida", Select)
        ent.set_options([(nome, i) for i, nome in dispositivos["entrada"]])
        sai.set_options([(nome, i) for i, nome in dispositivos["saida"]])
        salvo = self.app.banco.carregar("dispositivos", {})
        for sel, chave, lista in ((ent, "entrada", dispositivos["entrada"]), (sai, "saida", dispositivos["saida"])):
            for i, nome in lista:
                if _sem_indice(nome) == salvo.get(chave):
                    sel.value = i
                    break
        self.atualizar_cadeia()
        self.call_after_refresh(self._colunas)

    def on_resize(self):
        self._colunas()

    def _colunas(self):
        grid = self.query_one("#pedais", Grid)
        largura = self.query_one("#board").size.width - 2
        grid.styles.grid_size_columns = max(1, largura // 36)

    def atualizar_cadeia(self):
        pedais = [p for p in self.app.audio.get_pedais() if p.get_nome() in self.app.no_board]
        self.query_one(CadeiaSinal).atualizar(pedais, self.app.audio.get_amps())

    def recompor_board(self):
        grid = self.query_one("#pedais", Grid)
        grid.remove_children()
        grid.mount_all([PedalCase(p) for p in self.app.pedais_no_board()])
        self.atualizar_cadeia()

    @on(Select.Changed)
    def _dispositivo(self, event: Select.Changed):
        if event.value is Select.BLANK:
            return
        nome = next((n for n, v in event.select._options if v == event.value), "")
        chave = "entrada" if event.select.id == "entrada" else "saida"
        (self.app.audio.set_entrada if chave == "entrada" else self.app.audio.set_saida)(event.value)
        salvo = self.app.banco.carregar("dispositivos", {})
        salvo[chave] = _sem_indice(str(nome))
        self.app.banco.salvar("dispositivos", salvo)

    def on_footswitch_pisado(self, event: Footswitch.Pisado):
        self.atualizar_cadeia()
        self.app.banco.salvar_equipamento(event.equipamento)

    def on_alterado(self, event: Alterado):
        self.app.sujo.add(event.equipamento)

    def on_pedal_case_mover(self, event: PedalCase.Mover):
        audio = self.app.audio
        visiveis = [p for p in audio.get_pedais() if p.get_nome() in self.app.no_board]
        i = visiveis.index(event.case.equipamento)
        j = i + event.delta
        if not 0 <= j < len(visiveis):
            return
        # Move no áudio até passar o vizinho visível.
        alvo = visiveis[j]
        while (audio.get_pedais().index(event.case.equipamento) - audio.get_pedais().index(alvo)) * event.delta < 0:
            audio.mover_pedal(event.case.equipamento, event.delta)
        grid = self.query_one("#pedais", Grid)
        vizinho = grid.children[j]
        if event.delta < 0:
            grid.move_child(event.case, before=vizinho)
        else:
            grid.move_child(event.case, after=vizinho)
        self.app.salvar_ordem()
        self.atualizar_cadeia()

    def action_gravar(self):
        self.query_one(Gravador).action_gravar()

    def action_parar_gravacao(self):
        self.query_one(Gravador).action_parar()


def _sem_indice(nome: str) -> str:
    # "[ 3] Microfone | MME | In:2 Out:0" -> sem o índice, que muda entre execuções.
    return nome.split("]", 1)[-1].strip()


class CatalogoScreen(Screen):
    """Escolha quais pedais ficam no pedalboard."""

    BINDINGS = [Binding("space", "alternar", "Põe/tira do board")]

    def compose(self):
        yield Static("[bold #f3ead7]CATÁLOGO[/]  [#8a7f6d]enter/espaço põe ou tira o pedal do board[/]", id="titulo-cat")
        with Horizontal():
            yield ListView(*[ListItem(Static(self._linha(p)), name=p.get_nome())
                             for p in self.app.audio.get_pedais()], id="lista")
            yield Static(id="detalhe")
        yield Footer()

    def _linha(self, p):
        s = skin_de(p)
        t = Text()
        t.append("▐█▌ ", Style(color=s.corpo, bgcolor="#3a352d"))
        t.append("[x] " if p.get_nome() in self.app.no_board else "[ ] ",
                 Style(color="#ffb000" if p.get_nome() in self.app.no_board else "#6b6255"))
        t.append(f"{p.MARCA} ", Style(color="#8a7f6d"))
        t.append(p.MODELO, Style(color="#f3ead7", bold=True))
        return t

    def on_mount(self):
        self._detalhe(self.app.audio.get_pedais()[0])

    def _detalhe(self, p):
        s = skin_de(p)
        ctrl = "  ".join(c.rotulo for c in p.controles())
        self.query_one("#detalhe", Static).update(
            f"[{s.corpo}]{'█' * 22}[/]\n\n"
            f"[bold #f3ead7]{p.MARCA} {p.MODELO}[/]\n"
            f"[#8a7f6d]{p.ANO} · {p.get_tipo()}[/]\n\n"
            f"[#d8cfbd]{p.DESCRICAO}[/]\n\n"
            f"[#8a7f6d]CONTROLES[/]\n[#e8dcc0]{ctrl}[/]")

    def _pedal(self, item):
        return next(p for p in self.app.audio.get_pedais() if p.get_nome() == item.name)

    def on_list_view_highlighted(self, event: ListView.Highlighted):
        if event.item is not None:
            self._detalhe(self._pedal(event.item))

    def on_list_view_selected(self, event: ListView.Selected):
        self.action_alternar()

    def action_alternar(self):
        item = self.query_one(ListView).highlighted_child
        if item is None:
            return
        p = self._pedal(item)
        self.app.alternar_no_board(p)
        item.query_one(Static).update(self._linha(p))


class LogScreen(Screen):
    BINDINGS = [Binding("c", "copiar", "Copiar log")]

    def compose(self):
        yield Static("[bold #f3ead7]LOG[/]  [#8a7f6d]mensagens do motor de áudio[/]", id="titulo-cat")
        yield RichLog(id="log", wrap=True)
        yield Footer()

    def on_mount(self):
        log = self.query_one(RichLog)
        for linha in self.app.captura.linhas:
            log.write(linha)
        self.app.captura.novas.clear()
        self.set_interval(0.3, self._puxar)

    def _puxar(self):
        log = self.query_one(RichLog)
        while self.app.captura.novas:
            log.write(self.app.captura.novas.popleft())

    def action_copiar(self):
        self.app.copy_to_clipboard("\n".join(self.app.captura.linhas))
        self.notify("Log copiado.")


class App(TextualApp):
    CSS_PATH = "css/app.tcss"
    TITLE = "musicfx"
    ENABLE_COMMAND_PALETTE = False

    BINDINGS = [
        Binding("f1", "tela('board')", "Board"),
        Binding("f2", "tela('catalogo')", "Catálogo"),
        Binding("f3", "tela('log')", "Log"),
        Binding("ctrl+q", "sair", "Sair", priority=True),
    ]

    SCREENS = {"board": BoardScreen, "catalogo": CatalogoScreen, "log": LogScreen}

    def __init__(self):
        super().__init__()
        self.captura = CapturaLog()
        sys.stdout = self.captura
        self.audio = Init.audio
        self.banco = Init.banco
        self.banco.conectar()
        self.banco.criar_tabelas()
        self.sujo = set()
        self._restaurar()

    # --- estado persistido ---------------------------------------------------
    def _restaurar(self):
        for eq in list(self.audio.get_pedais()) + list(self.audio.get_amps()):
            self.banco.restaurar_equipamento(eq)
        ordem = self.banco.carregar("ordem")
        if ordem:
            self.audio.ordenar_pedais(ordem)
        todos = [p.get_nome() for p in self.audio.get_pedais()]
        self.no_board = set(self.banco.carregar("board", todos))
        for p in self.audio.get_pedais():
            if p.get_nome() not in self.no_board:
                p.ativo = False

    def salvar_ordem(self):
        self.banco.salvar("ordem", [p.get_nome() for p in self.audio.get_pedais()])

    def salvar_tudo(self):
        for eq in list(self.audio.get_pedais()) + list(self.audio.get_amps()):
            self.banco.salvar_equipamento(eq)
        self.salvar_ordem()
        self.banco.salvar("board", sorted(self.no_board))

    def pedais_no_board(self):
        return [p for p in self.audio.get_pedais() if p.get_nome() in self.no_board]

    def alternar_no_board(self, pedal):
        nome = pedal.get_nome()
        if nome in self.no_board:
            self.no_board.discard(nome)
            pedal.ativo = False
        else:
            self.no_board.add(nome)
        self.banco.salvar("board", sorted(self.no_board))
        board = self.get_screen("board")
        if board.is_mounted:
            board.recompor_board()

    # --- ações ---------------------------------------------------------------
    def on_mount(self):
        self.push_screen("board")
        self.set_interval(5.0, self._salvar_sujos)

    def _salvar_sujos(self):
        while self.sujo:
            self.banco.salvar_equipamento(self.sujo.pop())

    def action_tela(self, nome):
        if self.screen is not self.get_screen(nome):
            self.switch_screen(nome)

    def alternar_audio(self):
        power = self.get_screen("board").query_one(PowerSwitch)
        if power.ligado:
            self.audio.parar()
            power.ligado = False
            self.notify("Áudio desligado.")
        elif self.audio.iniciar():
            power.ligado = True
            self.notify("Áudio ligado.")
        else:
            self.notify("Não deu para iniciar o áudio: escolha INPUT e OUTPUT (detalhes no log, F3).",
                        severity="error")
        power.refresh()

    def action_alternar_audio(self):
        self.alternar_audio()

    def action_sair(self):
        try:
            if self.audio.gravacao_ativa():
                self.audio.parar_gravacao()
            if self.audio._stream is not None:
                self.audio.parar()
            self.salvar_tudo()
            self.banco.fechar_conexao()
        finally:
            self.captura.restaurar()
            self.exit()
