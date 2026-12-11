#pragma once

#include <QGuiApplication>
#include <QIcon>

namespace tanto {
inline bool setWindowIcon(const QString &resource)
{
    const QIcon icon(resource);
    if (icon.pixmap(32, 32).isNull()) {
        return false;
    }
    QGuiApplication::setWindowIcon(icon);
    return true;
}
}
