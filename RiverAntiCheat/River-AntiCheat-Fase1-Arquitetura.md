# River AntiCheat — Fase 1: Arquitetura Técnica

Documento de arquitetura. Nenhum módulo foi implementado ainda. Este é o passo que o projeto pede antes de qualquer código, para você aprovar o desenho antes de eu começar a construir.

Antes de tudo, uma honestidade que vale mais que qualquer promessa bonita: um anticheat em user-mode (sem driver de kernel) **eleva a barra contra o trapaceiro comum, mas não é à prova de tudo**. Quem usa cheat de kernel, ou injeta antes do anticheat subir, ou roda o cheat numa segunda máquina/overlay de captura externa, consegue escapar de parte das detecções. Isso não é defeito do projeto, é o limite do que roda sem driver. O caminho honesto é detectar bem o que dá para detectar, juntar evidências, e nunca banir por um sinal fraco isolado. Ao longo do documento eu marco onde cada módulo tem esse teto.

---

## 1. Visão geral da arquitetura

O River AntiCheat é um **programa externo** (`RiverAC.exe`), separado do jogo e do launcher. Ele roda ao lado do GTA/MTA, observa, junta evidências e conversa com um backend por HTTPS. Ele não altera o jogo, não injeta nada no processo do jogo e não modifica o Windows.

Três camadas:

**Camada local (no PC do jogador).** O `RiverAC.exe` com o núcleo e os módulos de detecção. Observa processos, DLLs, memória (leitura), integridade de arquivos, janelas/overlays e faz capturas de tela autorizadas. Classifica cada sinal com um peso e uma justificativa. Nada de banimento aqui: a máquina do jogador é hostil por definição, então ela só coleta e reporta.

**Camada de transporte.** HTTPS com WinHTTP, autenticação por sessão, proteção contra repetição (replay), versionamento de contrato. Manda batimentos (heartbeat), detecções e evidências. Recebe ordens (ex.: "capture a tela agora", "sua versão é obrigatória, atualize").

**Camada de servidor (backend).** Recebe as evidências, guarda com controle de acesso e retenção, calcula o risco juntando os sinais de vários módulos e ao longo do tempo, e é **onde as decisões sérias moram** (marcar para revisão, bloquear). O cliente nunca fala direto com o banco; só com a API.

A decisão fica no servidor de propósito: o cliente roda na máquina do trapaceiro, que pode mentir. O servidor é confiável. Então o cliente propõe, o servidor dispõe.

---

## 2. Estrutura de diretórios

```
RiverAntiCheat/
├── CMakeLists.txt            raiz do projeto, junta tudo
├── CMakePresets.json         presets de Debug e Release (VS 2022, x64)
├── README.md
│
├── Core/                     o coração, não sabe detectar nada sozinho
│   ├── AntiCheatCore/        liga tudo, dono do ciclo de vida
│   ├── ModuleManager/        carrega, liga e desliga os módulos
│   ├── EventDispatcher/      canal interno de eventos entre módulos
│   ├── TaskScheduler/        agenda tarefas periódicas e por evento
│   └── ApplicationLifecycle/ início, parada limpa, encerramento seguro
│
├── Modules/                  cada um detecta uma coisa, isolado dos outros
│   ├── ProcessMonitor/
│   ├── DLLMonitor/
│   ├── MemoryIntegrity/
│   ├── FileIntegrity/
│   ├── AntiTampering/        protege o próprio anticheat
│   ├── BehaviorAnalysis/     junta os sinais dos outros módulos
│   ├── ScreenshotCapture/
│   ├── VisualDetection/
│   ├── OverlayDetection/
│   └── GameIntegration/      fala (opcional) com um resource Lua do River
│
├── Security/
│   ├── Cryptography/         hashes e assinatura (BCrypt)
│   ├── DigitalSignature/     confere assinatura de DLLs e arquivos
│   ├── Integrity/            verificação de integridade reutilizável
│   ├── Authentication/       sessão e credencial do cliente
│   └── EvidenceProtection/   hash e selo das evidências
│
├── Network/
│   ├── HttpClient/           WinHTTP cru, com timeout e retry
│   ├── SessionClient/        abre e mantém a sessão com o backend
│   ├── Heartbeat/            batimento periódico
│   ├── EvidenceUploader/     envia detecções e imagens
│   └── UpdateClient/         confere versão obrigatória
│
├── Session/
│   ├── SessionManager/       estado da sessão atual
│   └── SessionState/         dados da sessão (id, início, jogador)
│
├── Logging/                  log local por categoria e nível
├── Configuration/            lê o anticheat.json, valida
├── Common/                   tipos, utilidades, resultados de erro
│
├── Models/                   para a detecção visual
│   ├── VisualModels/         arquivos de modelo (ONNX), fora do código
│   └── ModelManager/         carrega e troca modelo com verificação
│
├── Tests/
│   ├── Unit/  Integration/  Visual/  Security/  Performance/
│
├── Backend/                  contrato e esboço da API (o servidor em si é à parte)
│   ├── API/  Contracts/  Database/
│
├── Documentation/
└── Config/
    └── anticheat.example.json
```

Cada módulo expõe uma interface pequena (`IModule`: `Nome()`, `Iniciar()`, `Parar()`, `Pulso()`) e não conhece os outros. Eles só conversam pelo EventDispatcher. Assim dá para ligar, desligar ou trocar um módulo sem mexer no resto.

---

## 3. Responsabilidade de cada módulo

**AntiCheatCore.** Dono de tudo. Lê a configuração, cria o ModuleManager, abre a sessão com o backend, inicia o laço principal. Não detecta nada; orquestra.

**ModuleManager.** Carrega os módulos conforme a config (dá para desligar um módulo sem recompilar), liga, pulsa e para cada um. Se um módulo quebra, ele isola a falha e segue com os outros.

**EventDispatcher.** Fila de eventos interna. Um módulo publica "achei uma DLL nova X"; o BehaviorAnalysis e o Logging escutam. Desacopla quem acha de quem decide.

**TaskScheduler.** Agenda o que é periódico (conferir integridade a cada N segundos) e o que é por evento (capturar tela quando algo suspeito aparece), sempre com limite de frequência para não pesar.

**ProcessMonitor.** Lista os processos, olha assinatura e reputação, procura ferramentas conhecidas de manipulação (Cheat Engine, injetores, debuggers). Não bane por existir um debugger; registra e pondera.

**DLLMonitor.** Enumera as DLLs carregadas no processo do jogo, calcula hash SHA-256, confere assinatura digital e origem, acha módulo em pasta estranha ou sem assinatura. DLL desconhecida não é cheat automático; é evidência.

**MemoryIntegrity.** Lê (não escreve) a memória do processo do jogo, procura regiões executáveis que não pertencem a nenhum módulo conhecido, mudanças inesperadas em trechos que deveriam ser constantes. Teto honesto: em user-mode isso vê bastante, mas um cheat bem feito consegue se esconder; documentado no item 12.

**FileIntegrity.** Confere hash do executável do jogo, de arquivos essenciais do GTA e dos próprios arquivos do anticheat contra um manifesto assinado. Acha arquivo trocado ou faltando. Nunca apaga nem conserta nada sozinho.

**AntiTampering.** Protege o próprio anticheat: confere a própria integridade e assinatura, valida a config, percebe se um módulo foi desligado ou morto, registra encerramento inesperado. Sem técnicas de ocultação; só percepção e registro.

**BehaviorAnalysis.** O cérebro que correlaciona. Recebe os sinais de todos e monta um quadro: "DLL desconhecida + ferramenta conhecida + região de memória estranha + overlay suspeito = risco alto". Cada evidência tem peso e justificativa. Nunca conclui por um sinal só.

**ScreenshotCapture.** Evidência visual (ver item 6). Três modos: janela do jogo, área de trabalho inteira (só com autorização explícita) e por evento.

**VisualDetection.** Analisa as capturas localmente (OpenCV, opcionalmente um modelo ONNX) para achar cara de menu de cheat. Reconhece que overlays legítimos existem (Discord, NVIDIA, Steam) e não acusa por eles.

**OverlayDetection.** Olha janelas sobrepostas ao jogo: transparentes, sem borda, de processo estranho. Correlaciona com as capturas. Não acusa só por uma janela ser transparente.

**GameIntegration (opcional).** Se o River quiser, um resource Lua no servidor manda eventos do jogo (quem é o jogador, id da sessão) para o anticheat casar com o que ele vê. O anticheat funciona sem isso; a integração só enriquece.

---

## 4. Fluxo de execução

1. O launcher abre o `RiverAC.exe` junto com o jogo (o launcher já existe e **não será tocado**, como o projeto pede; ele só precisa chamar o exe).
2. O anticheat lê a config, confere a própria integridade (AntiTampering) e abre a sessão com o backend (recebe um id de sessão e uma credencial temporária).
3. O ModuleManager liga os módulos conforme a config.
4. O laço principal roda: o TaskScheduler dispara as verificações periódicas; os módulos publicam sinais no EventDispatcher; o BehaviorAnalysis acumula e pontua; o Heartbeat avisa o backend "estou vivo" e manda os sinais novos.
5. Em evento relevante, o ScreenshotCapture tira a foto, o VisualDetection analisa local, e só sobe para o backend o que precisa, com hash e selo.
6. O backend soma tudo, calcula o risco e decide (revisar, bloquear). O cliente nunca decide isso sozinho.
7. Ao fechar o jogo, o anticheat encerra limpo: para os módulos, fecha a sessão, grava o log final.

---

## 5. Comunicação entre os módulos

Tudo passa pelo **EventDispatcher**, num formato único de evento: `{ id, módulo de origem, categoria, severidade, timestamp, id da sessão, descrição, evidências, confiança }`. Severidades INFO/LOW/MEDIUM/HIGH/CRITICAL; estados CLEAN/SUSPECTED/UNDER_REVIEW/BLOCKED.

Nenhum módulo chama outro direto. Quem acha publica; quem se interessa escuta. O BehaviorAnalysis é só mais um ouvinte, o que correlaciona. Isso deixa ligar/desligar módulo sem quebrar nada, e deixa testar cada módulo sozinho.

---

## 6. Estratégia de captura de tela

Três modos, todos com limite de frequência e finalidade de segurança registrada:

**A. Janela do jogo (padrão).** Captura só a janela do MTA. Tecnologia preferida: **Windows Graphics Capture** (moderna, lida com DirectX melhor que o resto), com **Desktop Duplication** como alternativa e **BitBlt** só como último recurso. Guarda id único, id da sessão, timestamp, modo, resolução, processo e hash SHA-256.

**B. Área de trabalho inteira.** Só com **autorização explícita** do jogador, para investigação de caso de alta suspeita (quando o cheat desenha fora da janela do jogo). Nunca liga calado, nunca captura indiscriminadamente.

**C. Por evento.** Dispara quando outro módulo acha algo (DLL suspeita, overlay desconhecido, pedido do backend).

Limites honestos, que o módulo vai declarar e nunca esconder: tela cheia exclusiva, janela protegida, overlay desenhado por mecanismo próprio e minimização podem fazer a captura sair preta ou incompleta. O anticheat **não afirma** que uma captura representa tudo o que estava na tela quando não dá para garantir.

---

## 7. Estratégia de análise visual

A análise roda **local** sempre que possível, para não mandar imagem à toa. Fluxo: pré-processa com OpenCV (normaliza, acha regiões de interesse), extrai características, compara padrões; opcionalmente passa por um modelo ONNX de classificação. Saída: classe, confiança, região da imagem, descrição, modelo e versão usados.

Redução de falso positivo é parte do desenho, não um detalhe: o módulo conhece overlays legítimos (Discord, NVIDIA, Steam, Xbox Game Bar, MSI Afterburner, RivaTuner) e não os trata como cheat. E reconhece que uma imagem isolada não prova cheat: menu que pisca por um instante, interface que muda de cara, captura parcial. Por isso a imagem é **evidência com peso**, nunca veredito. Os modelos ficam fora do código, trocáveis, com verificação de integridade antes de carregar.

---

## 8. Estratégia de detecção de menus de cheat

Combinar sinais, não depender de um:

- **Visual:** cara de menu (layout, agrupamento de controles, ícones, caixas), não só texto. Palavra visível ajuda mas não decide.
- **Overlay:** janela sobreposta ao jogo, transparente ou sem borda, de processo sem assinatura confiável.
- **Processo e DLL:** ferramenta conhecida rodando, módulo injetado sem assinatura.
- **Memória:** região executável estranha associada ao desenho do overlay.

O BehaviorAnalysis cruza tudo com pesos. Um overlay transparente sozinho não acusa (pode ser legítimo); overlay transparente + DLL injetada sem assinatura + região de memória executável nova sobe o risco de verdade. Teto honesto: visão computacional **não** pega todo menu de cheat, e o documento não vai fingir que pega.

---

## 9. Integração com o MTA Blue

Antes de qualquer coisa específica, o passo é levantar o que o MTA Blue (que é o nosso fork) **realmente** expõe de forma legítima, sem inventar função. O River tem vantagem aqui: o cliente e o servidor são nossos, então a integração pode ser oficial, não uma gambiarra. Caminhos:

- Um resource Lua no servidor que manda ao anticheat (via backend) id da sessão, id do jogador e eventos do jogo, para casar "o que o anticheat vê na máquina" com "quem é o jogador no servidor".
- O que depende de mudança no cliente ou no servidor fica documentado antes de implementar.

Regra firme do projeto, que eu respeito: o anticheat funciona **sem** depender obrigatoriamente de Lua. A integração só enriquece a correlação.

---

## 10. Comunicação com o backend

WinHTTP, HTTPS, com: registro de sessão, heartbeat, envio de detecção, upload de screenshot e evidência, consulta do estado da sessão, encerramento, consulta de versão obrigatória. Proteções: autenticação por sessão, proteção contra replay (nonce + timestamp), validação de mensagem, timeout, retry com recuo, id único de sessão, versionamento de contrato. Credencial administrativa **nunca** mora no executável. O backend pode usar PostgreSQL, e o cliente nunca toca no banco direto.

---

## 11. Estratégia de segurança do próprio anticheat

O anticheat se protege sem usar truque sujo: confere a própria integridade e assinatura, valida a config, percebe se um módulo foi morto ou desligado, registra encerramento inesperado, e sela cada evidência com hash para ninguém adulterar no caminho. Nada de ocultar processo, nada de técnica destrutiva, nada de mexer no Windows. Teto honesto: em user-mode, quem tem privilégio de administrador na própria máquina consegue, com esforço, atrapalhar o anticheat. Por isso a decisão fica no servidor, e "o anticheat sumiu ou foi adulterado" **já é** um sinal que o servidor pondera.

---

## 12. Limitações técnicas (a parte mais honesta)

- **User-mode tem teto.** Cheat de kernel, ou que injeta antes do anticheat, ou que roda em DMA/segunda máquina, escapa de parte das detecções. Driver de kernel não entra na primeira versão (o projeto pede assim, e é a escolha certa para começar estável).
- **Leitura de memória** vê muito, mas um cheat bem feito se esconde (ofusca, remove de listas, roda em região protegida).
- **Captura de tela** pode sair preta em tela cheia exclusiva, janela protegida, ou overlay por mecanismo próprio.
- **Visão computacional** não pega todo menu; pega padrões conhecidos e levanta suspeita, não certeza.
- **Enumeração de processo/DLL** pode ser enganada por cheat sofisticado.
- **Conclusão:** isto barra o trapaceiro comum e a maioria dos cheats públicos, junta prova para os casos sérios, e não promete pegar o atacante avançado. Qualquer anticheat que te prometer 100% em user-mode está mentindo.

---

## 13. Estratégia de testes

Cada módulo com teste automático (GoogleTest): captura em várias resoluções, com jogo minimizado, imagem inválida, classificação de overlay legítimo, menu sintético, falso positivo, verificação de hash, enumeração de módulo, monitor de processo, análise de memória, integridade, comunicação com backend, upload, proteção contra replay, desempenho prolongado. Ambiente de teste controlado. **Sem cheat real** para validar: para a parte visual, um conjunto de imagens sintéticas e interfaces de teste (menus fictícios e overlays legítimos). Sem imagem de jogador real sem autorização.

---

## 14. Planejamento de desenvolvimento

Por etapas, cada uma compilando e testada antes da próxima, exatamente como o projeto exige:

1. Arquitetura (este documento) → **aguardando sua aprovação**
2. Core e infraestrutura (Core, Logging, Configuration, Common)
3. File Integrity
4. DLL Monitor
5. Process Monitor
6. Memory Integrity
7. Screenshot Capture
8. Visual Detection
9. Overlay Detection
10. AntiTampering
11. Behavior Analysis
12. Network e Backend
13. Integração com MTA Blue
14. Testes integrados e otimização
15. Documentação e entrega final

Cada fase vem com objetivo, arquitetura, arquivos, código completo (sem reticências, sem função vazia), dependências, config, instruções de compilação, testes e limitações.

---

## Pontos que dependem de você antes da Fase 2

Alguns desvios de rota que é melhor você decidir agora, porque mudam o começo:

1. **Backend:** o projeto cita PostgreSQL. O seu site hoje é MySQL. Faço o backend do anticheat em PostgreSQL à parte (como o projeto pede) ou aproveito o MySQL que você já tem, para não administrar dois bancos? Recomendo aproveitar o MySQL no começo e migrar se precisar.
2. **Onde o backend do anticheat roda:** na mesma VPS, ao lado do site, em outra porta? Recomendo isso.
3. **Compilação:** o seu ambiente aqui compila C++ para Windows no GitHub, igual ao jogo e ao launcher. Monto o mesmo esquema para o anticheat, para sair um `RiverAC.exe` pronto a cada versão.
4. **Captura de tela:** você topa pedir ao jogador, uma vez, autorização para o anticheat poder capturar a tela? Sem isso, o módulo visual fica limitado só à janela do jogo.

Ao aprovar esta arquitetura (e responder esses quatro pontos), eu começo a Fase 2, o Core, e te entrego compilando antes de seguir.
