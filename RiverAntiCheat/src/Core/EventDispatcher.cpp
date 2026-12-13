// River AntiCheat - Core/EventDispatcher.cpp
#include "Core/EventDispatcher.h"

namespace river {

int EventDispatcher::Subscribe(Handler handler) {
    std::lock_guard<std::mutex> lock(m_mutex);
    int id = m_next++;
    m_handlers.push_back({id, std::move(handler)});
    return id;
}

void EventDispatcher::Unsubscribe(int id) {
    std::lock_guard<std::mutex> lock(m_mutex);
    for (size_t i = 0; i < m_handlers.size(); ++i) {
        if (m_handlers[i].id == id) {
            m_handlers.erase(m_handlers.begin() + i);
            return;
        }
    }
}

void EventDispatcher::Publish(const Event& event) {
    // Copia a lista sob o lock, chama os handlers fora do lock, para um handler poder publicar sem travar.
    std::vector<Entry> copia;
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        copia = m_handlers;
    }
    for (auto& e : copia) {
        if (e.handler) e.handler(event);
    }
}

}  // namespace river
