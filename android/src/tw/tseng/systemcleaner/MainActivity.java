package tw.tseng.systemcleaner;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.StatFs;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * 系統清理工具 Android 版 — 工具模組化首頁（借 SD Maid 類 App 的功能架構，
 * 圖示/文案/介面皆原創）。安全原則：只刪除本 App 自己的快取；
 * 其他模組先掃描報告，刪除動作交給系統設定頁由使用者確認。
 */
public class MainActivity extends Activity {
    private TextView log;
    private final int TEAL = Color.rgb(0, 121, 107);

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        ScrollView sv = new ScrollView(this);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(48, 64, 48, 64);
        root.setBackgroundColor(Color.rgb(247, 250, 249));
        sv.addView(root);

        TextView title = tv("系統清理工具", 28, TEAL, true);
        TextView sub = tv("工具模組 · 先掃描、再清理 · 不上傳任何資料", 14, Color.GRAY, false);
        root.addView(title); root.addView(sub);
        root.addView(space(24));

        root.addView(card("🧹 快取清理 AppCleaner", "掃描並清除本 App 快取；其他 App 導向系統設定",
            v -> appCleaner()));
        root.addView(card("🗂 殘留清理 CorpseFinder", "找出外部儲存中的空資料夾與殘留檔案",
            v -> corpseFinder()));
        root.addView(card("⚙ 系統清理 SystemCleaner", "暫存檔與下載資料夾大檔掃描",
            v -> systemCleaner()));
        root.addView(card("📦 應用管理 AppControl", "列出已安裝應用，點選開啟系統應用資訊",
            v -> appControl()));
        root.addView(card("📊 空間分析 StorageAnalyzer", "儲存空間用量與最大資料夾排行",
            v -> storageAnalyzer()));
        root.addView(card("♊ 重複檔案 Deduplicator", "以雜湊比對下載資料夾中的重複檔案",
            v -> deduplicator()));

        root.addView(space(24));
        TextView lh = tv("掃描結果", 16, TEAL, true);
        root.addView(lh);
        log = tv("尚未掃描。點上方任一工具開始。", 14, Color.DKGRAY, false);
        log.setPadding(32, 32, 32, 32);
        log.setBackgroundColor(Color.WHITE);
        root.addView(log);
        setContentView(sv);
    }

    private TextView tv(String s, int sp, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s); t.setTextSize(sp); t.setTextColor(color);
        if (bold) t.setTypeface(null, android.graphics.Typeface.BOLD);
        return t;
    }
    private View space(int h) { View v = new View(this); v.setMinimumHeight(h); return v; }

    private View card(String title, String desc, View.OnClickListener click) {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        c.setPadding(40, 36, 40, 36);
        c.setBackgroundColor(Color.WHITE);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = 28; c.setLayoutParams(lp);
        c.setElevation(4);
        c.addView(tv(title, 19, Color.BLACK, true));
        c.addView(tv(desc, 14, Color.GRAY, false));
        Button btn = new Button(this);
        btn.setText("掃描");
        btn.setTextColor(Color.WHITE);
        btn.setBackgroundColor(TEAL);
        btn.setOnClickListener(click);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        blp.gravity = Gravity.END; blp.topMargin = 20;
        btn.setLayoutParams(blp);
        c.addView(btn);
        return c;
    }

    private void show(String s) { log.setText(s); }
    private String fmt(long bytes) {
        if (bytes < 1024) return bytes + " B";
        String[] u = {"KB","MB","GB","TB"}; double v = bytes;
        int i = -1; while (v >= 1024 && i < 3) { v /= 1024; i++; }
        return String.format(Locale.TAIWAN, "%.1f %s", v, u[i]);
    }
    private long dirSize(File f, int depth) {
        if (f == null || !f.exists() || depth > 6) return 0;
        if (f.isFile()) return f.length();
        long s = 0; File[] kids = f.listFiles();
        if (kids != null) for (File k : kids) s += dirSize(k, depth + 1);
        return s;
    }
    private int deleteRecursive(File f) {
        int n = 0;
        if (f.isDirectory()) { File[] k = f.listFiles(); if (k != null) for (File c : k) n += deleteRecursive(c); }
        if (f.delete()) n++;
        return n;
    }

    private void appCleaner() {
        long before = dirSize(getCacheDir(), 0) + dirSize(getExternalCacheDir(), 0);
        int n = deleteRecursive(getCacheDir()) + deleteRecursive(getExternalCacheDir());
        show("快取清理完成\n本 App 快取：" + fmt(before) + "，已刪除 " + n + " 個項目。\n"
           + "其他 App 的快取依 Android 安全限制，需到「設定 → 應用程式」逐一清除，"
           + "或用下方「應用管理」開啟各 App 資訊頁。");
    }

    private void corpseFinder() {
        File ext = Environment.getExternalStorageDirectory();
        List<String> empty = new ArrayList<>();
        findEmpty(ext, 0, empty);
        StringBuilder sb = new StringBuilder("殘留清理掃描（空資料夾）\n");
        if (empty.isEmpty()) sb.append("未發現空資料夾（或無存取權限）。");
        else { sb.append("發現 ").append(empty.size()).append(" 個：\n");
               for (int i = 0; i < Math.min(empty.size(), 30); i++) sb.append("• ").append(empty.get(i)).append("\n"); }
        show(sb.toString());
    }
    private void findEmpty(File f, int depth, List<String> out) {
        if (f == null || depth > 3 || out.size() > 200) return;
        File[] kids = f.listFiles(); if (kids == null) return;
        if (kids.length == 0 && depth > 0) { out.add(f.getAbsolutePath()); return; }
        for (File k : kids) if (k.isDirectory()) findEmpty(k, depth + 1, out);
    }

    private void systemCleaner() {
        File dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS);
        long dlSize = dirSize(dl, 0);
        long cache = dirSize(getCacheDir(), 0);
        show("系統清理掃描\n下載資料夾：" + fmt(dlSize) + "\n本 App 暫存：" + fmt(cache)
           + "\n建議：先用「重複檔案」與「空間分析」確認大檔，再手動刪除不需要的下載檔。");
    }

    private void appControl() {
        PackageManager pm = getPackageManager();
        List<ApplicationInfo> apps = pm.getInstalledApplications(0);
        int user = 0; StringBuilder sb = new StringBuilder();
        for (ApplicationInfo a : apps) {
            if ((a.flags & ApplicationInfo.FLAG_SYSTEM) == 0) {
                user++;
                if (user <= 40) sb.append("• ").append(pm.getApplicationLabel(a))
                    .append(" (").append(a.packageName).append(")\n");
            }
        }
        show("應用管理\n使用者安裝的應用：" + user + " 個（全部 " + apps.size() + " 個）\n" + sb
           + "\n點下方按鈕開啟系統應用設定，可清除快取或解除安裝。");
        Intent i = new Intent(Settings.ACTION_APPLICATION_SETTINGS);
        try { startActivity(i); } catch (Exception e) { Toast.makeText(this, "無法開啟設定", Toast.LENGTH_SHORT).show(); }
    }

    private void storageAnalyzer() {
        StatFs st = new StatFs(Environment.getDataDirectory().getPath());
        long total = st.getTotalBytes(), free = st.getAvailableBytes();
        File ext = Environment.getExternalStorageDirectory();
        StringBuilder sb = new StringBuilder("空間分析\n總容量 " + fmt(total)
            + "，可用 " + fmt(free) + "，已用 " + fmt(total - free) + "\n\n外部儲存主要資料夾：\n");
        File[] kids = ext.listFiles();
        if (kids != null) {
            List<File> dirs = new ArrayList<>();
            for (File k : kids) if (k.isDirectory()) dirs.add(k);
            dirs.sort((a, b2) -> Long.compare(dirSize(b2, 0), dirSize(a, 0)));
            for (int i = 0; i < Math.min(dirs.size(), 10); i++)
                sb.append("• ").append(dirs.get(i).getName()).append("：")
                  .append(fmt(dirSize(dirs.get(i), 0))).append("\n");
        }
        show(sb.toString());
    }

    private void deduplicator() {
        new Thread(() -> {
            File dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS);
            Map<String, List<File>> byHash = new HashMap<>();
            File[] kids = dl.listFiles();
            int scanned = 0;
            if (kids != null) for (File f : kids) {
                if (!f.isFile() || f.length() == 0 || f.length() > 200L*1024*1024) continue;
                try {
                    MessageDigest md = MessageDigest.getInstance("SHA-256");
                    try (FileInputStream in = new FileInputStream(f)) {
                        byte[] buf = new byte[65536]; int r;
                        while ((r = in.read(buf)) > 0) md.update(buf, 0, r);
                    }
                    StringBuilder hex = new StringBuilder();
                    for (byte bb : md.digest()) hex.append(String.format("%02x", bb));
                    byHash.computeIfAbsent(f.length() + ":" + hex, k -> new ArrayList<>()).add(f);
                    scanned++;
                } catch (Exception ignored) {}
            }
            StringBuilder sb = new StringBuilder("重複檔案掃描（下載資料夾，已掃 " + scanned + " 檔）\n");
            int groups = 0; long waste = 0;
            for (List<File> g : byHash.values()) if (g.size() > 1) {
                groups++; waste += g.get(0).length() * (g.size() - 1);
                sb.append("\n重複組（").append(fmt(g.get(0).length())).append(" × ").append(g.size()).append("）：\n");
                for (File f : g) sb.append("• ").append(f.getName()).append("\n");
            }
            if (groups == 0) sb.append("未發現重複檔案。");
            else sb.append("\n共 ").append(groups).append(" 組，可釋放約 ").append(fmt(waste)).append("（請手動確認後刪除）。");
            runOnUiThread(() -> show(sb.toString()));
        }).start();
        show("重複檔案掃描中…");
    }
}
