// River AntiCheat - Core/EventDispatcher.h
// Canal interno de eventos. Os modulos publicam; os interessados escutam. Desacopla quem acha de quem decide.
#pragma once

#include "Core/Event.h"
#include <functional>
#include <vector>
#include <mutex>

namespace river {

class EventDispatcher {
public:
    using Handler = std::function<void(const Event&)>;

    // Registra um ouvinte. Devolve um id para poder remover depois.
    int Subscribe(Handler handler);
    void Unsubscribe(int id);

    // Publica um evento para todos os ouvintes.
    void Publish(const Event& event);

private:
    struct Entry {
        int id;
        Handler handler;
    };
    std::mutex m_mutex;
    std::vector<Entry> m_handlers;
    int m_next = 1;
};

}  // namespace river
