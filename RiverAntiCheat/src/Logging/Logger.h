// River AntiCheat - Logging/Logger.h
// Log central por categoria e nivel. Escreve no console e num arquivo. Thread-safe.
#pragma once

#include "Common/Types.h"
#include <string>
#include <mutex>
#include <fstream>

namespace river {

class Logger {
public:
    // Instancia unica do log do processo.
    static Logger& Instance();

    // Abre o arquivo de log. nivelMinimo descarta o que estiver abaixo.
    void Open(const std::string& filePath, LogLevel nivelMinimo);
    void Close();

    void Log(LogLevel level, LogCategory category, const std::string& message);

    // Atalhos por nivel.
    void Info(LogCategory c, const std::string& m) { Log(LogLevel::Info, c, m); }
    void Warn(LogCategory c, const std::string& m) { Log(LogLevel::Warning, c, m); }
    void Error(LogCategory c, const std::string& m) { Log(LogLevel::Error, c, m); }
    void Debug(LogCategory c, const std::string& m) { Log(LogLevel::Debug, c, m); }

private:
    Logger() = default;
    ~Logger();
    Logger(const Logger&) = delete;
    Logger& operator=(const Logger&) = delete;

    std::mutex m_mutex;
    std::ofstream m_file;
    LogLevel m_min = LogLevel::Info;
    bool m_open = false;
};

}  // namespace river
