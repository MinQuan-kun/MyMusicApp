plugins {
    id("com.android.application")
}
val googleWebClientId = providers.gradleProperty("MIKU_GOOGLE_WEB_CLIENT_ID")
    .orElse(providers.environmentVariable("MIKU_GOOGLE_WEB_CLIENT_ID"))
    .getOrElse("").trim()
    // Public OAuth audience for this project; Android registration supplies package/SHA-1.
    .ifEmpty { "662819733179-na9h80pellpnf5q43fc0ot9ugdgp381e.apps.googleusercontent.com" }
require(googleWebClientId.isEmpty() || googleWebClientId.matches(Regex("[0-9]+(?:-[A-Za-z0-9_-]+)?\\.apps\\.googleusercontent\\.com"))) {
    "MIKU_GOOGLE_WEB_CLIENT_ID must be a public Google Web OAuth client ID."
}
android {
    namespace = "com.minh.mikumusic"
    compileSdk = 35
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "com.minh.mikumusic"
        minSdk = 24
        targetSdk = 35
        versionCode = 3
        versionName = "0.2.1"
        buildConfigField("String", "GOOGLE_WEB_CLIENT_ID", "\"$googleWebClientId\"")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        isCoreLibraryDesugaringEnabled = true
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            val store = providers.environmentVariable("MIKU_KEYSTORE").orNull
            if (store != null) {
                signingConfig = signingConfigs.create("personal") {
                    storeFile = file(store)
                    storePassword = providers.environmentVariable("MIKU_STORE_PASSWORD").orNull
                    keyAlias = providers.environmentVariable("MIKU_KEY_ALIAS").getOrElse("miku")
                    keyPassword = providers.environmentVariable("MIKU_KEY_PASSWORD").orNull
                }
            }
        }
    }
    packaging { resources.excludes += setOf("META-INF/DEPENDENCIES", "META-INF/INDEX.LIST") }
    sourceSets.getByName("test").resources.srcDir("../../../shared/fixtures")
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
dependencies {
    constraints {
        implementation("androidx.fragment:fragment:1.8.6") {
            because("Credential provider dependencies must support the Activity Result API")
        }
    }
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("androidx.recyclerview:recyclerview:1.4.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.9.0")
    implementation("androidx.credentials:credentials:1.5.0")
    implementation("androidx.credentials:credentials-play-services-auth:1.5.0")
    implementation("com.google.android.libraries.identity.googleid:googleid:1.2.1")
    implementation("com.google.android.gms:play-services-base:18.5.0")
    implementation("androidx.room:room-runtime:2.7.1")
    annotationProcessor("androidx.room:room-compiler:2.7.1")
    implementation("androidx.media3:media3-exoplayer:1.6.1")
    implementation("androidx.media3:media3-session:1.6.1")
    implementation("androidx.media3:media3-datasource-okhttp:1.6.1")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("com.github.teamnewpipe:NewPipeExtractor:v0.27.2") {
        exclude(group = "org.mozilla", module = "rhino-engine")
    }
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs_nio:2.1.5")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}
tasks.withType<Test>().configureEach {
    inputs.property("youtubeSmokeUrl", providers.environmentVariable("MIKU_YOUTUBE_SMOKE_URL").getOrElse(""))
}
