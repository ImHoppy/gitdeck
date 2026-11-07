package dev.gitdeck;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A full-screen WebView on a gitd server; the first launch asks for its login URL. */
public class MainActivity extends Activity {
    private static final String KEY = "url";
    private WebView web;
    /** scheme://host[:port] of the gitd server; anything else is handed off to the system browser. */
    private String origin;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setStatusBarColor(Color.parseColor("#1e1e1e"));
        getWindow().setNavigationBarColor(Color.parseColor("#1e1e1e"));
        // Android 15 draws edge to edge: keep the page clear of the status bar, nav bar and keyboard
        View root = getWindow().getDecorView();
        root.setBackgroundColor(Color.parseColor("#1e1e1e"));
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.ime() | WindowInsets.Type.displayCutout());
            findViewById(android.R.id.content).setPadding(bars.left, bars.top, bars.right, bars.bottom);
            return insets;
        });
        String url = prefs().getString(KEY, null);
        if (url == null) showSetup(null);
        else open(url, state);
    }

    private SharedPreferences prefs() {
        return getSharedPreferences("gitdeck", MODE_PRIVATE);
    }

    private void open(String url, Bundle state) {
        origin = originOf(url);
        web = new WebView(this);
        web.setBackgroundColor(Color.parseColor("#1e1e1e"));
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setUserAgentString(s.getUserAgentString() + " gitdeck-app");
        CookieManager.getInstance().setAcceptCookie(true);
        web.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest req) {
                Uri uri = req.getUrl();
                if (origin != null && origin.equals(originOf(uri.toString()))) return false;
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, uri));
                } catch (ActivityNotFoundException e) {
                    // nothing installed can open it; stay put
                }
                return true;
            }

            @Override
            public void onReceivedError(WebView v, WebResourceRequest req, WebResourceError err) {
                if (req.isForMainFrame()) showSetup("Can't reach gitd: " + err.getDescription());
            }
        });
        setContentView(web);
        getWindow().getDecorView().requestApplyInsets();
        if (state == null || web.restoreState(state) == null) web.loadUrl(url);
    }

    private void showSetup(String error) {
        if (web != null) {
            web.destroy();
            web = null;
        }
        int pad = (int) (24 * getResources().getDisplayMetrics().density);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER_VERTICAL);
        box.setPadding(pad, pad, pad, pad);
        box.setBackgroundColor(Color.parseColor("#1e1e1e"));

        TextView hint = new TextView(this);
        hint.setTextColor(error == null ? Color.LTGRAY : Color.parseColor("#f85149"));
        hint.setText(error == null ? "gitd login URL, as printed by gitd (http://host:port/login?token=…)" : error);
        box.addView(hint);

        EditText field = new EditText(this);
        field.setInputType(InputType.TYPE_TEXT_VARIATION_URI);
        field.setTextColor(Color.WHITE);
        field.setSingleLine(true);
        field.setText(prefs().getString(KEY, ""));
        box.addView(field);

        Button go = new Button(this);
        go.setText("Connect");
        go.setOnClickListener(v -> {
            String url = field.getText().toString().trim();
            if (url.isEmpty()) return;
            if (!url.contains("://")) url = "http://" + url;
            prefs().edit().putString(KEY, url).apply();
            open(url, null);
        });
        box.addView(go);
        setContentView(box);
        getWindow().getDecorView().requestApplyInsets();
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        if (web != null) web.saveState(out);
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent e) {
        if (code == KeyEvent.KEYCODE_BACK && web != null && web.canGoBack()) {
            web.goBack();
            return true;
        }
        return super.onKeyDown(code, e);
    }

    @Override
    public boolean onKeyLongPress(int code, KeyEvent e) {
        if (code != KeyEvent.KEYCODE_BACK) return super.onKeyLongPress(code, e);
        showSetup(null);
        return true;
    }

    private static String originOf(String url) {
        Uri u = Uri.parse(url);
        String scheme = u.getScheme();
        String host = u.getHost();
        if (scheme == null || host == null) return null;
        int port = u.getPort();
        return scheme + "://" + host + (port >= 0 ? ":" + port : "");
    }
}
