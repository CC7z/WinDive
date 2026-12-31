package dev.boru.remote;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.widget.*;
import java.net.URI;

public final class Remote extends Activity {
    private final int mint = 0xff72ecd0, bg = 0xff101521, muted = 0xffb9c8dc;
    private SharedPreferences prefs;
    private LinearLayout body;
    private EditText pc, mac, relay, secret;
    private TextView status;
    private int dp(int n) { return Math.round(getResources().getDisplayMetrics().density * n); }

    private void row(View view, int height, int gap) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, height < 0 ? -2 : dp(height));
        params.topMargin = dp(gap);
        body.addView(view, params);
    }

    private TextView label(String text, int size, int color, int gap) {
        TextView v = new TextView(this);
        v.setText(text);
        v.setTextSize(size);
        v.setTextColor(color);
        if (size > 18) v.setTypeface(Typeface.DEFAULT_BOLD);
        row(v, -1, gap);
        return v;
    }

    private void box(View view, int color) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(color);
        shape.setCornerRadius(dp(15));
        view.setBackground(shape);
        view.setPadding(dp(15), 0, dp(15), 0);
        row(view, 54, 10);
    }

    private EditText input(String key, String hint) {
        EditText v = new EditText(this);
        v.setHint(hint);
        v.setTextColor(0xfff7faff);
        v.setHintTextColor(0xff96a6be);
        v.setTextSize(16);
        v.setSingleLine();
        v.setInputType(InputType.TYPE_CLASS_TEXT | (key == null ?
                InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_URI));
        if (key != null) v.setText(prefs.getString(key, ""));
        else v.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        box(v, 0xff1b2538);
        return v;
    }

    private void button(String title, boolean primary, View.OnClickListener action) {
        Button v = new Button(this);
        v.setAllCaps(false);
        v.setText(title);
        v.setTextColor(primary ? bg : mint);
        v.setTextSize(16);
        v.setOnClickListener(action);
        box(v, primary ? mint : 0xff233248);
    }

    private String value(EditText v) { return v.getText().toString().trim(); }

    private void open(boolean deck) {
        try {
            URI url = Wake.origin(value(pc));
            prefs.edit().putString("pc", url.toString()).apply();
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url.toString() + (deck ? "#panel" : "")))
                    .addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (RuntimeException e) { show("PC adresini ve varsayılan tarayıcıyı kontrol edin."); }
    }

    private void show(String msg) {
        status.setText(msg);
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show();
    }

    private void wake(View source, boolean away) {
        String address = value(mac), host = value(relay), key = value(secret);
        secret.setText("");
        source.setEnabled(false);
        new Thread(() -> {
            String response;
            try {
                if (away) Wake.remote(Wake.origin(host), key);
                else Wake.local(Wake.packet(address));
                prefs.edit().putString(away ? "relay" : "mac", away ? host : address).apply();
                response = "Uyandırma paketi gönderildi. PC açılınca bağlanın.";
            } catch (IllegalArgumentException e) { response = "Adresi veya anahtarı kontrol edin."; }
            catch (Exception e) { response = "Paket gönderilemedi. Ağ bağlantısını kontrol edin."; }
            String result = response;
            runOnUiThread(() -> { source.setEnabled(true); if (!isDestroyed()) show(result); });
        }).start();
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = getSharedPreferences("devices", MODE_PRIVATE);
        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(bg);
        scroll.setOnApplyWindowInsetsListener((v,insets) -> {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(dp(22),dp(20),dp(22),dp(36));
        scroll.addView(body);
        label("B Ö R Ü    /    MOBİL", 13, mint, 4);
        label("Bilgisayarına bağlan", 27, 0xffffffff, 10);
        label("Özel ağdaki BörüAI adresi güvenli tarayıcında açılır.", 15, muted, 6);
        pc = input("pc", "https://pc.ad.ts.net");
        button("S25  ·  Kumandayı aç", true, v -> open(false));
        button("A7  ·  Kısayol panelini aç", false, v -> open(true));
        label("Ev ağında uyandır", 21, 0xffffffff, 26);
        label("Bilgisayarın Ethernet MAC adresini gir.", 14, muted, 5);
        mac = input("mac", "00:11:22:33:44:55");
        button("Uyandırma paketi gönder", false, v -> wake(v, false));
        label("Ev dışından uyandır", 21, 0xffffffff, 26);
        label("Evde açık kalan cihazın adresini ve anahtarını gir. Anahtar kaydedilmez.", 14, muted, 5);
        relay = input("relay", "https://ev.ad.ts.net");
        secret = input(null, "Uyandırma anahtarı");
        button("Ev ağı üzerinden uyandır", false, v -> wake(v, true));
        status = label("", 15, mint, 16);
        setContentView(scroll);
    }
}
