package com.logistics.ledger.mobile

import android.Manifest
import android.content.ContentValues
import android.content.pm.PackageManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.MediaStore
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.FileProvider
import java.io.File

class MainActivity : TauriActivity() {
  // 等待「允许安装未知应用」授权后要安装的更新包
  var pendingInstallUri: Uri? = null
  var pendingInstallPath: String? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    // dj56 原生桥：机型识别 / 一键更新安装 / 打开链接
    webView.addJavascriptInterface(Dj56Bridge(this), "Dj56Native")
  }

  override fun onResume() {
    super.onResume()
    // 从「允许安装未知应用」设置页回来且已授权：直接拉起安装器
    val uri = pendingInstallUri
    if (uri != null && canInstallPackages()) {
      pendingInstallUri = null
      launchInstaller(uri)
    }
  }

  override fun onRequestPermissionsResult(
    requestCode: Int, permissions: Array<out String>, grantResults: IntArray
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    val path = pendingInstallPath
    if (requestCode == 5601 && path != null &&
      grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
      pendingInstallPath = null
      Dj56Bridge(this).installApk(path)
    }
  }

  fun canInstallPackages(): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
      packageManager.canRequestPackageInstalls()

  fun launchInstaller(uri: Uri): Boolean {
    return try {
      val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      startActivity(intent)
      true
    } catch (e: Exception) {
      false
    }
  }
}

class Dj56Bridge(private val activity: MainActivity) {
  @JavascriptInterface
  fun deviceModel(): String {
    val brand = Build.BRAND ?: ""
    val model = Build.MODEL ?: ""
    return if (brand.isNotEmpty() && !model.lowercase().startsWith(brand.lowercase())) {
      "$brand $model"
    } else {
      model
    }
  }

  @JavascriptInterface
  fun androidVersion(): String = Build.VERSION.RELEASE ?: ""

  /**
   * 更新包先复制到手机 Download 目录（文件管理可见），再直接拉起
   * 系统安装界面覆盖安装。返回状态字符串：
   * installing=已拉起安装器；need_permission=已打开允许安装设置，
   * 授权回来自动继续安装；error:...=失败原因。
   */
  @JavascriptInterface
  fun installApk(path: String): String {
    return try {
      val src = File(path)
      if (!src.exists()) return "error:更新包文件不存在"
      // 安卓9及以下写 Download 需存储权限，先申请，授权后自动继续
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q &&
        activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) !=
          PackageManager.PERMISSION_GRANTED) {
        activity.pendingInstallPath = path
        activity.requestPermissions(
          arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), 5601)
        return "need_permission"
      }
      val uri = copyToDownload(src) ?: return "error:复制到 Download 目录失败"
      if (!activity.canInstallPackages()) {
        activity.pendingInstallUri = uri
        val intent = Intent(
          Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
          Uri.parse("package:" + activity.packageName)
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        activity.startActivity(intent)
        return "need_permission"
      }
      if (activity.launchInstaller(uri)) "installing" else "error:拉起安装器失败"
    } catch (e: Exception) {
      "error:" + (e.message ?: e.javaClass.simpleName)
    }
  }

  /** 复制到 Download：安卓10+走 MediaStore（免权限），旧系统直写目录。 */
  private fun copyToDownload(src: File): Uri? {
    val name = src.name
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      val resolver = activity.contentResolver
      // 同名旧包先删，避免 Download 里堆积 (1)(2) 副本
      resolver.delete(
        MediaStore.Downloads.EXTERNAL_CONTENT_URI,
        MediaStore.Downloads.DISPLAY_NAME + "=?",
        arrayOf(name)
      )
      val values = ContentValues().apply {
        put(MediaStore.Downloads.DISPLAY_NAME, name)
        put(MediaStore.Downloads.MIME_TYPE, "application/vnd.android.package-archive")
        put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
        put(MediaStore.Downloads.IS_PENDING, 1)
      }
      val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
        ?: return null
      resolver.openOutputStream(uri)?.use { out ->
        src.inputStream().use { it.copyTo(out) }
      } ?: return null
      values.clear()
      values.put(MediaStore.Downloads.IS_PENDING, 0)
      resolver.update(uri, values, null, null)
      return uri
    }
    val dir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
    if (!dir.exists()) dir.mkdirs()
    val dest = File(dir, name)
    src.inputStream().use { input ->
      dest.outputStream().use { input.copyTo(it) }
    }
    return FileProvider.getUriForFile(
      activity, activity.packageName + ".fileprovider", dest
    )
  }

  @JavascriptInterface
  fun openUrl(url: String): Boolean {
    return try {
      val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(intent)
      true
    } catch (e: Exception) {
      false
    }
  }
}
