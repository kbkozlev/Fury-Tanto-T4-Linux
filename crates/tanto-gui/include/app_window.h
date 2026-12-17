#pragma once

#include <QGuiApplication>
#include <QWindow>
#include <cstddef>
#include <cstdint>

namespace tanto {
inline std::size_t waylandDisplay()
{
#if QT_CONFIG(wayland)
    if (auto *app = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>()) {
        return reinterpret_cast<std::size_t>(app->display());
    }
#endif
    return 0;
}

inline std::uint64_t x11Window()
{
    const QWindow *window = QGuiApplication::focusWindow();
    return window && QGuiApplication::platformName() == QLatin1String("xcb") ? window->winId() : 0;
}
}
