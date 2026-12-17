# dj56 R8 keep 规则（2026-12-17）
# Tauri/Jackson 反射：PluginManager 启动时反射建 ObjectMapper，
# Jackson 无 consumer keep 规则，混淆会启动崩（2026-12-16 实锤）。
-keep class com.fasterxml.** { *; }
-keep class app.tauri.** { *; }
-keep class com.logistics.ledger.mobile.** { *; }
# 原生桥 JS 接口方法名不能混淆
-keepclassmembers class com.logistics.ledger.mobile.Dj56Bridge {
  @android.webkit.JavascriptInterface <methods>;
}
# Kotlin 元数据与反射
-keepattributes Signature,Exceptions,InnerClasses,EnclosingMethod,*Annotation*
-keepattributes RuntimeVisibleAnnotations,RuntimeInvisibleAnnotations
-keep class kotlin.Metadata { *; }
-dontwarn kotlin.**
-dontwarn kotlinx.**
# AndroidX / Material consumer 规则已自带，这里兜底
-dontwarn androidx.**
-dontwarn com.google.android.material.**
-keep class androidx.core.content.FileProvider { *; }
-dontwarn java.beans.**
