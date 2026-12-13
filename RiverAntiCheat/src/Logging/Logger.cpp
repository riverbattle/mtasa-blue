// River AntiCheat - Logging/Logger.cpp
#include "Logging/Logger.h"
#include <iostream>
#include <ctime>
#include <cstdio>

namespace river {

Logger& Logger::Instance() {
    static Logger instance;
    return instance;
}

Logger::~Logger() {
    Close();
}

void Logger::Open(const std::string& filePath, LogLevel nivelMinimo) {
    std::lock_guard<std::mutex> lock(m_mutex);
    m_min = nivelMinimo;
    if (m_file.is_open()) m_file.close();
    m_file.open(filePath, std::ios::out | std::ios::app);
    m_open = m_file.is_open();
}

void Logger::Close() {
    std::lock_guard<std::mutex> lock(m_mutex);
    if (m_file.is_open()) m_file.close();
    m_open = false;
}

static std::string Timestamp() {
    std::time_t t = std::time(nullptr);
    std::tm tm{};
#if defined(_WIN32)
    localtime_s(&tm, &t);
#else
    localtime_r(&t, &tm);
#endif
    char buf[40];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d %02d:%02d:%02d",
                  tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec);
    return buf;
}

void Logger::Log(LogLevel level, LogCategory category, const std::string& message) {
    if (static_cast<int>(level) < static_cast<int>(m_min)) return;
    std::lock_guard<std::mutex> lock(m_mutex);
    std::string line = "[" + Timestamp() + "] [" + ToString(level) + "] [" + ToString(category) + "] " + message;
    std::cout << line << std::endl;
    if (m_open) {
        m_file << line << "\n";
        m_file.flush();
    }
}

}  // namespace river
