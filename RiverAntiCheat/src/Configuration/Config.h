// River AntiCheat - Configuration/Config.h
// Le o anticheat.json. Validado na carga. Sem biblioteca externa: parser JSON minimo e proprio,
// suficiente para a config simples do anticheat (objeto plano de chave->valor string/numero/bool).
#pragma once

#include "Common/Result.h"
#include <string>
#include <map>
#include <cstdint>

namespace river {

class Config {
public:
    // Carrega do arquivo. Se faltar, usa os padroes e retorna aviso, nao erro fatal.
    Status Load(const std::string& filePath);

    std::string GetString(const std::string& key, const std::string& padrao) const;
    std::int64_t GetInt(const std::string& key, std::int64_t padrao) const;
    bool GetBool(const std::string& key, bool padrao) const;

private:
    std::map<std::string, std::string> m_values;  // tudo guardado como texto; convertido ao ler
};

}  // namespace river
