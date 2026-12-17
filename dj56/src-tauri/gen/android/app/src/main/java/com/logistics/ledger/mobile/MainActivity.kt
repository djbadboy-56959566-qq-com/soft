package com.logistics.ledger.mobile

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.FileProvider
import java.io.File

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    // dj56 原生桥：机型识别 / 一键更新安装 / 打开链接
    webView.addJavascriptInterface(Dj56Bridge(this), "Dj56Native")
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

  /** 拉起系统安装器安装已下载的更新 APK；返回是否成功拉起。 */
  @JavascriptInterface
  fun installApk(path: String): Boolean {
    return try {
      val file = File(path)
      if (!file.exists()) return false
      val uri: Uri = FileProvider.getUriForFile(
        activity, activity.packageName + ".fileprovider", file
      )
      val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/vnd.android.package-archive")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      }
      activity.startActivity(intent)
      true
    } catch (e: Exception) {
      false
    }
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
