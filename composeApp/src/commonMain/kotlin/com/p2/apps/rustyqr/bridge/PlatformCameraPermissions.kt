package com.p2.apps.rustyqr.bridge

import com.p2.apps.rustyqr.model.CameraPermissions

/** [CameraPermissions] backed by the platform bridge. */
internal object PlatformCameraPermissions : CameraPermissions {
    override fun isGranted(): Boolean = isCameraPermissionGranted()

    override fun isPermanentlyDenied(): Boolean = isCameraPermissionPermanentlyDenied()

    override fun request(onResult: (Boolean) -> Unit) = requestCameraPermission(onResult)

    override fun openSettings() = openAppSettings()
}
