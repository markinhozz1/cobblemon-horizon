# Cobblemon for Horizon (BETA)

> [!WARNING]
> **Status: BETA** — Este projeto está em fase **Beta** (em desenvolvimento ativo). Nem todas as mecânicas avançadas do Cobblemon Java (como modelos 3D animados de Pokémon andando livremente no mundo e batalhas multiplayer completas) estão finalizadas ainda, e mudanças podem ocorrer entre atualizações.

> [!CAUTION]
> **Aviso de Compatibilidade** — Este mod **não funciona nas versões mais recentes do Horizon**. Ele foi compilado e testado exclusivamente para a versão **Horizon Nightly `2026-11-22` (commit `f1bb66f` / SDK `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`, Minecraft 26.3, API `0.2`)**.

Port em Rust/WASM do mod **Cobblemon (`1.8.4`)** para o **Horizon (Minecraft 26.3)**, mantendo os IDs originais (`cobblemon:*`), texturas, modelos 3D, receitas e idiomas.

## Recursos atuais (Beta)

- **National Pokédex completa**: todas as **1.025 espécies** com stats base, tipos, catch rates e evoluções autênticas.
- **Catálogo completo**: **500 blocos** e **378 itens puros** (`cobblemon:*`) com texturas, modelos 3D e **29 idiomas** (incluindo `pt_br` e `en_us`).
- **Party HUD & Persistência**: overlay HUD de 6 slots da equipe + salvamento persistente da Party, **PC com 30 boxes** e **Pokédex**.
- **Captura e Progressão**: Poké Balls interativas com matemática autêntica de captura (Gen 5–9 + multiplicadores por bola), cura com Medicines/Berries, Exp/Rare Candies e Pedras de Evolução.
- **Estações Funcionais**: Healing Machine, PC, Pasture, Display Case, Monitor, 7 Campfire Pots (**117 receitas** + **27 receitas de Brewing**), Fossil Analyzer & Restoration Tank (**15 fósseis**) e 7 Gilded Chests.
- **644 receitas Horizon 26.3**: crafting, smelting, blasting, smoking, campfire, stonecutting e smithing.
- **Comandos**: `/cobblemon info`, `/cobblemon party`, `/cobblemon wild`, `/cobblemon battle attack`, `/cobblemon battle run`, `/cobblemon heal`, `/cobblemon pokedex`, `/cobblemon pc`.

## Instalação

1. Baixe `dist/cobblemon.hmod` (ou na aba **Releases**).
2. Copie `cobblemon.hmod` para a pasta `horizon-mods/` do Horizon (`%APPDATA%\horizon\horizon-mods\`).
3. Ative adicionando `mod.cobblemon:true` em `horizon-mods.txt`.
4. Inicie o Horizon Nightly `2026-11-22` (`f1bb66f`).

## Créditos

Mod original **Cobblemon** criado por **The Cobblemon Team**. Este repositório é um port não-oficial em Beta para o motor Horizon.
