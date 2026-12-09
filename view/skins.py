"""Aparência de cada equipamento: cores do gabinete, knobs, serigrafia e o
tipo de footswitch, para que cada pedal seja reconhecido de longe como o
modelo real."""
from dataclasses import dataclass, field
from math import sqrt

from rich.style import Style
from rich.text import Text

FUNDO_BOARD = "#16130f"


@dataclass
class Skin:
    corpo: str                  # cor do gabinete
    texto: str                  # cor da serigrafia
    knob: str = "#121212"
    ponteiro: str = "#f4f4f4"
    foco: str = "#ffd166"       # destaque do knob em foco
    led: str = "#ff2a1a"
    layout: str = "stomp"       # boss | stomp | ts | round | wah | amp
    largura: int = 24
    arte: list[str] = field(default_factory=list)   # linhas em markup Rich
    rodape: str = ""            # logo da marca, embaixo
    nome_boss: tuple[str, str] = ("", "")             # ("Distortion", "DS-1")
    switch: str = "#c9c9c9"     # cor do footswitch metálico
    sigla: str = ""             # nome curto para a cadeia de sinal


def _boss(cor, texto, nome, modelo, sigla, ponteiro="#f4f4f4"):
    return Skin(corpo=cor, texto=texto, layout="boss", largura=32, nome_boss=(nome, modelo),
                sigla=sigla, ponteiro=ponteiro)


SKINS: dict[str, Skin] = {
    # --- BOSS compactos: gabinete colorido, pedal com borracha preta e logo --
    "BossDistortionDS1": _boss("#f26a1b", "#111111", "Distortion", "DS-1", "DS-1"),
    "BossBD2BluesDriver": _boss("#1d64c8", "#f2f2f2", "Blues Driver", "BD-2", "BD-2"),
    "BossCE5Chorus": _boss("#8cc8e6", "#111111", "Chorus Ensemble", "CE-5", "CE-5"),
    "BossDD3Delay": _boss("#ecebe4", "#111111", "Digital Delay", "DD-3", "DD-3"),
    "BossRV6Reverb": _boss("#1a2552", "#e9e9e9", "Reverb", "RV-6", "RV-6"),
    "NS2NoiseSuppressor": _boss("#ecebe4", "#111111", "Noise Suppressor", "NS-2", "NS-2"),
    "BossTR2Tremolo": _boss("#1f7a57", "#f2f2f2", "Tremolo", "TR-2", "TR-2"),

    # --- Ibanez: verde, chapa retangular grande como pedal ------------------
    "IbanezTS808": Skin(
        corpo="#3f8f3a", texto="#f1f1e6", layout="ts", largura=24, sigla="TS808",
        arte=["[#f1f1e6]OVERDRIVE PRO[/]", "[bold #101010 on #3f8f3a] TS808 [/]"],
        rodape="[bold #f1f1e6]Ibanez[/]", switch="#357a31"),

    # --- Klon: dourado, centauro, knobs pretos -------------------------------
    "KlonCentaur": Skin(
        corpo="#c8a64b", texto="#1b1408", largura=26, sigla="KLON",
        arte=["[bold #1b1408]C E N T A U R[/]", "[#1b1408]professional overdrive[/]"],
        rodape="[bold #1b1408]KLON[/]", switch="#e1e1e1"),

    # --- Big Muff: chapa prateada, serigrafia vermelha e preta ----------------
    "EHXBigMuff": Skin(
        corpo="#c6c9cd", texto="#121212", largura=30, sigla="MUFF",
        arte=["[#121212]electro-harmonix[/]",
              "[bold #c8102e]█▄▄ █ █▀▀   █▀▄▀█ █ █ █▀▀ █▀▀[/]",
              "[bold #c8102e]█▄█ █ █▄█   █ ▀ █ █▄█ █▀  █▀ [/]",
              "[bold #121212]π[/] [#121212]distortion/sustainer[/]"],
        rodape="[#121212]NEW YORK CITY[/]", switch="#8d9196"),

    # --- RAT: preto, letras brancas grandes ----------------------------------
    "ProCoRAT": Skin(
        corpo="#141414", texto="#f2f2f2", knob="#3a3a3a", largura=32, sigla="RAT",
        arte=["[bold #f2f2f2]█▀█ ▄▀█ ▀█▀[/]", "[bold #f2f2f2]█▀▄ █▀█  █ [/]", "[#bdbdbd]distortion[/]"],
        rodape="[bold #f2f2f2]ProCo[/]"),

    # --- MXR: gabinetes pequenos, logo em script -----------------------------
    "MXRPhase90": Skin(
        corpo="#f27a1a", texto="#141414", largura=19, sigla="PH90",
        arte=["", "[bold italic #141414]phase 90[/]"],
        rodape="[bold #141414]MXR[/]"),
    "MXRDynaComp": Skin(
        corpo="#c4161c", texto="#f6f6f6", largura=26, sigla="DYNA",
        arte=["", "[bold italic #f6f6f6]dyna comp[/]"],
        rodape="[bold #f6f6f6]MXR[/]"),

    # --- Fuzz Face: redondo, é literalmente uma cara -------------------------
    "DallasFuzzFace": Skin(
        corpo="#c3141e", texto="#f6f0e4", largura=30, layout="round", sigla="FUZZ",
        arte=["[bold italic #f6f0e4]Fuzz Face[/]"],
        rodape="[#f6f0e4]DALLAS ARBITER[/]", switch="#d4d4d4"),

    # --- Cry Baby: preto, pedal de borracha ----------------------------------
    "DunlopCryBabyGCB95": Skin(
        corpo="#121212", texto="#e8e8e8", largura=22, layout="wah", sigla="WAH",
        rodape="[bold #e8e8e8]Dunlop[/]"),

    # --- Marshall Plexi: painel dourado, logo branco em tolex preto ----------
    "MarshallPlexiSuperLead1959": Skin(
        corpo="#d9b65e", texto="#1a1408", knob="#151515", ponteiro="#d9b65e", layout="amp",
        largura=0, sigla="PLEXI", led="#ff3b1f"),
}

PADRAO = Skin(corpo="#555555", texto="#f0f0f0", sigla="FX")


def skin_de(equipamento) -> Skin:
    return SKINS.get(type(equipamento).__name__, PADRAO)


# --- desenhos de footswitch -------------------------------------------------

def desenho_boss(skin: Skin):
    """Chapa do pedal na cor do gabinete com a borracha preta e o logo BOSS."""
    def f(w, h, ativo):
        corpo = Style(bgcolor=skin.corpo)
        borracha = Style(color="#2d2d2d", bgcolor="#151515")
        logo = Style(color="#e6e6e6", bgcolor="#151515", bold=True)
        t = Text()
        for i in range(h):
            if i == 0:
                t.append(" ▗" + "▄" * (w - 4) + "▖ ", Style(color="#151515", bgcolor=skin.corpo))
            elif i == h - 2:
                t.append(" ", corpo)
                t.append("B O S S".center(w - 2), logo)
                t.append(" ", corpo)
            elif i == h - 1:
                t.append(" ▝" + "▀" * (w - 4) + "▘ ", Style(color="#151515", bgcolor=skin.corpo))
            else:
                t.append(" ", corpo)
                friso = "─" * (w - 6) if i % 2 else " " * (w - 6)
                t.append("  " + friso + "  ", borracha)
                t.append(" ", corpo)
            if i < h - 1:
                t.append("\n")
        return t
    return f


def desenho_stomp(skin: Skin):
    """Footswitch metálico redondo."""
    def f(w, h, ativo):
        corpo = Style(bgcolor=skin.corpo)
        metal = Style(color=skin.switch, bgcolor=skin.corpo)
        topo = Style(color="#f5f5f5" if ativo else skin.switch, bgcolor=skin.corpo)
        t = Text()
        linhas = [("▄███▄", topo), ("▀███▀", metal)]
        topo_pad = max(0, (h - 2) // 2)
        for i in range(h):
            j = i - topo_pad
            if 0 <= j < 2:
                txt, st = linhas[j]
                p = (w - 5) // 2
                t.append(" " * p, corpo)
                t.append(txt, st)
                t.append(" " * (w - 5 - p), corpo)
            else:
                t.append(" " * w, corpo)
            if i < h - 1:
                t.append("\n")
        return t
    return f


def desenho_ts(skin: Skin):
    """Chapa retangular grande do TS808, com o logo Ibanez."""
    def f(w, h, ativo):
        corpo = Style(bgcolor=skin.corpo)
        chapa = Style(color="#2c6a29", bgcolor=skin.switch)
        logo = Style(color="#f1f1e6", bgcolor=skin.switch, bold=True)
        t = Text()
        for i in range(h):
            t.append(" ", corpo)
            if i == h - 2:
                t.append("Ibanez".center(w - 2), logo)
            elif i == 0 or i == h - 1:
                t.append("━" * (w - 2), Style(color="#2a5f27", bgcolor=skin.corpo))
            else:
                t.append((" " if i % 2 else "·") * (w - 2), chapa)
            t.append(" ", corpo)
            if i < h - 1:
                t.append("\n")
        return t
    return f


def desenho_rocker(skin: Skin):
    """Chave POWER de amp com lâmpada vermelha (jewel lamp)."""
    def f(w, h, ativo):
        painel = Style(bgcolor=skin.corpo)
        t = Text(style=painel)
        lamp = Style(color="#ff3b1f" if ativo else "#4a1a12", bgcolor=skin.corpo, bold=True)
        chave = Style(color="#f0f0f0", bgcolor="#151515", bold=True)
        t.append(" ◆ ", lamp)
        t.append(" ON " if ativo else " OFF", chave)
        t.append("\n")
        t.append(" POWER".ljust(w), Style(color=skin.texto, bgcolor=skin.corpo, bold=True))
        return t
    return f


def tampa_redonda(largura: int, linhas: int, cor: str, topo: bool) -> Text:
    """Metade de uma elipse em meia-blocos: topo/base do Fuzz Face."""
    altura_px = linhas * 2
    cx = (largura - 1) / 2
    t = Text()

    def dentro(x, py):
        dy = (altura_px - py - 0.5) / altura_px if topo else (py + 0.5) / altura_px
        if dy >= 1:
            return False
        meia = (largura / 2) * sqrt(1 - dy * dy)
        return abs(x - cx) <= meia - 0.3

    for r in range(linhas):
        for x in range(largura):
            a, b = dentro(x, 2 * r), dentro(x, 2 * r + 1)
            if a and b:
                t.append("█", Style(color=cor, bgcolor=FUNDO_BOARD))
            elif a:
                t.append("▀", Style(color=cor, bgcolor=FUNDO_BOARD))
            elif b:
                t.append("▄", Style(color=cor, bgcolor=FUNDO_BOARD))
            else:
                t.append(" ", Style(bgcolor=FUNDO_BOARD))
        if r < linhas - 1:
            t.append("\n")
    return t
