plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
android {
    namespace = "org.netdoctor.mobile"
    compileSdk = 35
    defaultConfig { applicationId = "org.netdoctor.mobile"; minSdk = 26; targetSdk = 35; versionCode = 8; versionName = "0.8.0" }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
}
