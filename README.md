# Rowser 0.1.1

Экспериментальный браузер на Rust с собственным HTML/DOM-движком, без WebView, Chromium и Servo. Android 8+, ARM64. Интерфейс egui, сеть reqwest/rustls. Пока без CSS, JavaScript, изображений и изоляции сайтов. Не использовать для конфиденциальных данных.

Сборка: Actions → Build Android APK → Run workflow → Artifacts → rowser-android-arm64. Распакуйте ZIP и установите подписанный тестовый APK. Отладочный ключ может меняться между сборками.

Локальная сборка: Rust, Android SDK 34, NDK 27.2.12479018, `cargo install cargo-apk --locked`, `rustup target add aarch64-linux-android`, `cargo apk build --lib`.

Компиляция и тестирование пока не подтверждены.
