"""Persistência do pedalboard em SQLite.

Guarda num esquema chave/valor (JSON) o estado de cada pedal e amp
(ligado/desligado e posição dos knobs), a ordem da cadeia de sinal e os
dispositivos de áudio escolhidos."""
import json
import sqlite3
from pathlib import Path


class Banco:
    def __init__(self, nome_banco="data/musicfx.db"):
        self.nome_banco = nome_banco
        self.conexao = None

    def conectar(self):
        Path(self.nome_banco).parent.mkdir(parents=True, exist_ok=True)
        self.conexao = sqlite3.connect(self.nome_banco)

    def criar_tabelas(self):
        self.conexao.execute(
            "CREATE TABLE IF NOT EXISTS estado (chave TEXT PRIMARY KEY, valor TEXT NOT NULL)")
        self.conexao.commit()

    def salvar(self, chave: str, valor):
        self.conexao.execute(
            "INSERT INTO estado (chave, valor) VALUES (?, ?) "
            "ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor",
            (chave, json.dumps(valor)))
        self.conexao.commit()

    def carregar(self, chave: str, padrao=None):
        linha = self.conexao.execute("SELECT valor FROM estado WHERE chave = ?", (chave,)).fetchone()
        if linha is None:
            return padrao
        try:
            return json.loads(linha[0])
        except json.JSONDecodeError:
            return padrao

    # --- atalhos -------------------------------------------------------------
    def salvar_equipamento(self, equipamento):
        self.salvar(f"equip:{equipamento.get_nome()}", equipamento.estado())

    def restaurar_equipamento(self, equipamento):
        estado = self.carregar(f"equip:{equipamento.get_nome()}")
        if estado:
            equipamento.restaurar(estado)

    def fechar_conexao(self):
        if self.conexao is not None:
            self.conexao.close()
            self.conexao = None
