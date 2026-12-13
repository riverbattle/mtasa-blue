# River AntiCheat

Anticheat externo do River Battle. Programa separado (`RiverAC.exe`), em C++, user-mode, que roda ao lado do jogo, observa, junta evidências e conversa com o backend. Não altera o jogo, não injeta nada, não mexe no Windows.

Este repositório está na **Fase 2 (Core e infraestrutura)**. Os módulos de detecção entram nas fases seguintes, cada um registrado no `AntiCheatCore`.

## O que já existe (Fase 2)

- **Common** — tipos base (`Types.h`), resultado de operação (`Result.h`).
- **Logging** — log por categoria e nível, no console e em arquivo, thread-safe.
- **Configuration** — leitura do `anticheat.json`.
- **Core** — o coração que não detecta nada sozinho:
  - `EventDispatcher` — canal de eventos entre módulos (publica/escuta).
  - `IModule` — interface pequena que todo módulo de detecção vai implementar.
  - `ModuleManager` — liga, pulsa e para os módulos, isolando a falha de um.
  - `ApplicationLifecycle` — parada limpa (Ctrl+C, fechamento).
  - `AntiCheatCore` — orquestra tudo e roda o laço principal com o batimento (heartbeat).
- `main.cpp` — ponto de entrada.

O laço principal já manda um **batimento** periódico. Na Fase 12 (backend) isso vira um `POST` ao servidor; se o batimento parar, o servidor entende que o anticheat caiu e derruba o jogador. É assim que "fechar o anticheat = cair do servidor".

## Como compilar

Precisa de CMake 3.20+ e um compilador C++20. No Windows, Visual Studio 2022.

### Visual Studio 2022
Abra a pasta do projeto no VS 2022 (ele reconhece o `CMakeLists.txt`), escolha o preset `windows-release` e compile. O `RiverAC.exe` sai em `build/`.

### Linha de comando (Windows)
```
cmake --preset windows-release
cmake --build build --config Release
```

O `RiverAC.exe` fica em `build/Release/`. A config de exemplo é copiada para o lado dele como `anticheat.json`.

## Rodar

```
RiverAC.exe --config anticheat.json
```

Ele escreve o log em `RiverAC.log` e no console. Encerra limpo com Ctrl+C.

## Config (`anticheat.json`)

```json
{
  "log_file": "RiverAC.log",
  "tick_ms": 1000,
  "heartbeat_ms": 15000,
  "backend_url": "https://jogueriver.pro",
  "capture_desktop_allowed": false
}
```

## Próximas fases

3. File Integrity · 4. DLL Monitor · 5. Process Monitor · 6. Memory Integrity · 7. Screenshot Capture · 8. Visual Detection · 9. Overlay Detection · 10. AntiTampering · 11. Behavior Analysis · 12. Network e Backend · 13. Integração com o MTA Blue · 14. Testes e otimização · 15. Documentação e entrega.

Cada fase compila e é testada antes da próxima. Nada de módulo simulado nem detecção fictícia.
