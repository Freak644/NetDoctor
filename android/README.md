# NetDoctor for Android

The Kotlin application uses Android network capabilities and link properties. It requests INTERNET and ACCESS_NETWORK_STATE. No root, location or storage permission is required. The minimum SDK is 26. Private DNS status is available from API 28.

## Try the app

1. Install the test APK and launch NetDoctor. Its test package is `org.netdoctor.mobile.localtest`. It can coexist with `org.netdoctor.mobile` from the Gradle project. The temporary key is separate from your signing identity.
2. With airplane mode active, check the disconnected state. Restore Wi-Fi and verify the transport updates.
3. Enable **Allow tests to example.com** and run a site test. Review DNS time, TCP connection time and the HTTP status over HTTPS. These checks do not measure download speed.
4. Enable repeat mode and wait for two readings. Switch networks or leave the app. Repeat mode should stop. An in-flight OS request can finish after cancellation, but stale results are discarded.
5. Enable recording in History, run a check and confirm a saved row. Clear it and restart. Use Tests to review the sharing sheet before choosing a destination.

## GitHub Actions

Push to dev and open the Android run. Download **netdoctor-android-debug**, extract the zip and install app-debug.apk. For an additional emulator launch test, put `[android-smoke]` in the latest dev commit message before pushing. The emulator job runs a local-only launch on API 35 and saves **mobile-overview** with a screenshot and UI hierarchy. Manual dispatch also requests the emulator once the workflow exists on the default branch.

CI debug signatures can vary across runners. A differently signed build with the same ID cannot replace an existing app in place. Preserve any needed history before removing an older test installation.

## Local build

Use JDK 17, Gradle 8.9, Android SDK platform 35 and build tools 35.0.0. Configure ANDROID_HOME. From the android directory run

```bash
gradle :app:assembleDebug :app:testDebugUnitTest :app:lintDebug
```

Find the APK in app/build/outputs/apk/debug/. For distribution, build a release with your own protected long-term signing key. Neither signing keys nor credentials belong in the repository.
