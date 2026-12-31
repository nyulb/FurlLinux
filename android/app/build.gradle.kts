plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val root = rootDir.parentFile
/** The version of Furl, which the whole workspace takes from one place. */
val furl = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""").find(root.resolve("Cargo.toml").readText())!!.groupValues.drop(1)

android {
    namespace = "io.github.nyulb.furl"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    defaultConfig {
        applicationId = "io.github.nyulb.furl"
        minSdk = 28
        targetSdk = 36
        versionName = furl.joinToString(".")
        versionCode = furl.fold(0) { all, part -> all * 100 + part.toInt() } * 100 + 1 // the last number counts the packages of a version
    }
    buildTypes {
        // For phones. Signed with the key of this PC, which is enough to install it by hand.
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "rules.pro")
            signingConfig = signingConfigs.getByName("debug")
            ndk { abiFilters += "arm64-v8a" }
        }
        // For the emulator as well.
        debug { ndk { abiFilters += listOf("arm64-v8a", "x86_64") } }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    androidResources {
        localeFilters += listOf("en", "hu")
        // for the languages of apps in the settings of Android
        generateLocaleConfig = true
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
}

/** The engine, by cargo, which knows itself what has changed. */
abstract class Engine : DefaultTask() {
    @get:Input abstract val processors: MapProperty<String, String>
    @get:Internal abstract val source: DirectoryProperty
    @get:OutputDirectory abstract val out: DirectoryProperty
    @get:Inject abstract val run: ExecOperations
    @get:Inject abstract val files: FileSystemOperations

    @TaskAction
    fun build() = processors.get().forEach { (name, folder) ->
        val from = source.get().asFile
        run.exec {
            workingDir = from
            commandLine("./build-android.sh", name, "build", "--release", "-p", "furl-android")
        }
        files.copy {
            from("$from/target/$name-linux-android/release/libfurl_android.so")
            into(out.dir(folder))
        }
    }
}
/** The licences, for the page about Furl. */
abstract class Notices : DefaultTask() {
    @get:InputFiles abstract val texts: ConfigurableFileCollection
    @get:OutputDirectory abstract val out: DirectoryProperty
    @get:Inject abstract val files: FileSystemOperations

    @TaskAction
    fun copy() { files.sync { from(texts); into(out) } }
}
androidComponents.onVariants { variant ->
    val notices = tasks.register<Notices>("noticesFor${variant.name.replaceFirstChar(Char::uppercase)}") {
        texts.from(root.resolve("LICENSE"), root.resolve("THIRD-PARTY-NOTICES.md"), rootDir.resolve("licences/Apache-2.0.txt"))
    }
    variant.sources.assets?.addGeneratedSourceDirectory(notices, Notices::out)
    val all = mapOf("aarch64" to "arm64-v8a", "x86_64" to "x86_64")
    val engine = tasks.register<Engine>("engineFor${variant.name.replaceFirstChar(Char::uppercase)}") {
        processors = if (variant.buildType == "release") all.filterKeys { it == "aarch64" } else all
        source = root
        outputs.upToDateWhen { false }
    }
    variant.sources.jniLibs?.addGeneratedSourceDirectory(engine, Engine::out)
}
