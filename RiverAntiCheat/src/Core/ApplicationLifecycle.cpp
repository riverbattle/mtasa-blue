// River AntiCheat - Core/ApplicationLifecycle.cpp
#include "Core/ApplicationLifecycle.h"
#include "Logging/Logger.h"
#include <csignal>

#if defined(_WIN32)
#include <windows.h>
#endif

namespace river {

std::atomic<bool> ApplicationLifecycle::s_running{true};

namespace {
void OnSignal(int) {
    ApplicationLifecycle::RequestStop();
}
}  // namespace

#if defined(_WIN32)
static BOOL WINAPI OnConsoleCtrl(DWORD) {
    ApplicationLifecycle::RequestStop();
    return TRUE;
}
#endif

void ApplicationLifecycle::Install() {
    std::signal(SIGINT, OnSignal);
    std::signal(SIGTERM, OnSignal);
#if defined(_WIN32)
    SetConsoleCtrlHandler(OnConsoleCtrl, TRUE);
#endif
}

bool ApplicationLifecycle::ShouldRun() {
    return s_running.load();
}

void ApplicationLifecycle::RequestStop() {
    if (s_running.exchange(false)) {
        Logger::Instance().Info(LogCategory::Core, "Parada pedida, encerrando limpo");
    }
}

}  // namespace river
