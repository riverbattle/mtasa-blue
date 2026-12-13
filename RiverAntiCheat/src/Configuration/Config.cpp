// River AntiCheat - Configuration/Config.cpp
// Parser JSON minimo para um objeto plano. Nao e um parser completo de JSON; cobre o que a config usa:
// um objeto de pares "chave": valor, onde valor e string, numero, true/false ou null. Sem aninhamento.
#include "Configuration/Config.h"
#include <fstream>
#include <sstream>
#include <cctype>

namespace river {

namespace {

// Avanca pulando espacos e virgulas.
void SkipSpace(const std::string& s, size_t& i) {
    while (i < s.size() && (std::isspace(static_cast<unsigned char>(s[i])) || s[i] == ',')) ++i;
}

// Le uma string entre aspas, tratando \" e \\.
bool ReadString(const std::string& s, size_t& i, std::string& out) {
    if (i >= s.size() || s[i] != '"') return false;
    ++i;
    out.clear();
    while (i < s.size() && s[i] != '"') {
        if (s[i] == '\\' && i + 1 < s.size()) {
            char c = s[i + 1];
            switch (c) {
                case 'n': out.push_back('\n'); break;
                case 't': out.push_back('\t'); break;
                case '"': out.push_back('"'); break;
                case '\\': out.push_back('\\'); break;
                case '/': out.push_back('/'); break;
                default: out.push_back(c); break;
            }
            i += 2;
        } else {
            out.push_back(s[i]);
            ++i;
        }
    }
    if (i >= s.size()) return false;
    ++i;  // fecha aspas
    return true;
}

// Le um valor escalar nao-string (numero, true, false, null) ate o proximo separador.
std::string ReadBareValue(const std::string& s, size_t& i) {
    std::string out;
    while (i < s.size() && s[i] != ',' && s[i] != '}' && !std::isspace(static_cast<unsigned char>(s[i]))) {
        out.push_back(s[i]);
        ++i;
    }
    return out;
}

}  // namespace

Status Config::Load(const std::string& filePath) {
    std::ifstream f(filePath, std::ios::binary);
    if (!f.is_open()) {
        return Status::Fail(ErrorCode::ConfigNotFound, "config nao encontrada: " + filePath);
    }
    std::stringstream ss;
    ss << f.rdbuf();
    std::string s = ss.str();

    size_t i = 0;
    SkipSpace(s, i);
    if (i >= s.size() || s[i] != '{') {
        return Status::Fail(ErrorCode::ConfigInvalid, "config nao comeca com '{'");
    }
    ++i;
    while (true) {
        SkipSpace(s, i);
        if (i < s.size() && s[i] == '}') break;
        std::string key;
        if (!ReadString(s, i, key)) {
            return Status::Fail(ErrorCode::ConfigInvalid, "esperava uma chave entre aspas");
        }
        SkipSpace(s, i);
        if (i >= s.size() || s[i] != ':') {
            return Status::Fail(ErrorCode::ConfigInvalid, "esperava ':' depois da chave " + key);
        }
        ++i;
        SkipSpace(s, i);
        std::string value;
        if (i < s.size() && s[i] == '"') {
            if (!ReadString(s, i, value)) {
                return Status::Fail(ErrorCode::ConfigInvalid, "string nao fechada no valor de " + key);
            }
        } else {
            value = ReadBareValue(s, i);
        }
        m_values[key] = value;
        SkipSpace(s, i);
        if (i >= s.size()) break;
        if (s[i] == '}') break;
    }
    return Status::Ok();
}

std::string Config::GetString(const std::string& key, const std::string& padrao) const {
    auto it = m_values.find(key);
    return it == m_values.end() ? padrao : it->second;
}

std::int64_t Config::GetInt(const std::string& key, std::int64_t padrao) const {
    auto it = m_values.find(key);
    if (it == m_values.end()) return padrao;
    try {
        return std::stoll(it->second);
    } catch (...) {
        return padrao;
    }
}

bool Config::GetBool(const std::string& key, bool padrao) const {
    auto it = m_values.find(key);
    if (it == m_values.end()) return padrao;
    return it->second == "true" || it->second == "1";
}

}  // namespace river
