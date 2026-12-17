# THIS FILE IS AUTO-GENERATED. DO NOT MODIFY!!

# Copyright 2020-2023 Tauri Programme within The Commons Conservancy
# SPDX-License-Identifier: Apache-2.0
# SPDX-License-Identifier: MIT

-keep class com.logistics.ledger.mobile.* {
  native <methods>;
}

-keep class com.logistics.ledger.mobile.WryActivity {
  public <init>(...);

  void setWebView(com.logistics.ledger.mobile.RustWebView);
  java.lang.Class getAppClass(...);
  int getId();
  java.lang.String getVersion();
  int startActivity(...);
}

-keep class com.logistics.ledger.mobile.Ipc {
  public <init>(...);

  @android.webkit.JavascriptInterface public <methods>;
}

-keep class com.logistics.ledger.mobile.RustWebView {
  public <init>(...);

  void loadUrlMainThread(...);
  void loadHTMLMainThread(...);
  void evalScript(...);
  java.lang.String getCookies(java.lang.String);
  void clearAllBrowsingData();
}

-keep class com.logistics.ledger.mobile.RustWebChromeClient,com.logistics.ledger.mobile.RustWebViewClient {
  public <init>(...);
}
