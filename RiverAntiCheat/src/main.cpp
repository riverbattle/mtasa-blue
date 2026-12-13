// River AntiCheat - main.cpp
// Ponto de entrada. Monta o lifecycle, inicia o Core e roda ate pedirem parada.
#include "Core/AntiCheatCore.h"
#include "Core/ApplicationLifecycle.h"
#include "Logging/Logger.h"
#include <string>

int main(int argc, char** argv) {
    using namespace river;

    std::string configPath = "anticheat.json";
    for (int i = 1; i < argc - 1; ++i) {
        if (std::string(argv[i]) == "--config") {
            configPath = argv[i + 1];
        }
    }

    ApplicationLifecycle::Install();

    AntiCheatCore core;
    Status s = core.Init(configPath);
    if (!s.ok()) {
        Logger::Instance().Error(LogCategory::Core, std::string("falha ao iniciar: ") + s.message());
        return 1;
    }

    core.Run();
    core.Shutdown();
    return 0;
}
