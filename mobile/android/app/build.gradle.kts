plugins {
    id("com.android.application")
}

android {
    namespace = "com.example.vncemobiledemo"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.example.vncemobiledemo"
        // Vulkan or OpenGL ES 3 for wgpu, and AAudio for sound: Android 8 and later.
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    // The game's library is built by cargo-ndk into src/main/jniLibs/<abi>/ (see
    // README.md); Gradle packs whatever is there.
}
