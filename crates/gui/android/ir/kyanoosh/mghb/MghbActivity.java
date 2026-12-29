// اکتیویتی کمکی برنامه — زیرکلاس NativeActivity برای قابلیت‌هایی که NDK ندارد:
//   ۱) onActivityResult برای SAF (انتخاب/ایجاد سند) → JNI
//   ۲) EditText مخفی برای IME (تایپ فارسی/میانجی‌های ترکیبی) → JNI
//   ۳) نمایش/پنهان‌کردن صفحه‌کلید نرم‌افزاری و ارتفاع IME
// بسته: ir.kyanoosh.mghb؛ امضا: MghbActivity (android:has_code=true در manifest)
package ir.kyanoosh.mghb;

import android.content.Intent;
import android.graphics.Rect;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;

public class MghbActivity extends android.app.NativeActivity {
    // کدهای درخواست (باید با ثابت‌های Rust یکی باشند)
    public static final int REQ_OPEN = 7101;
    public static final int REQ_CREATE = 7102;

    private EditText imeView;
    private int topInset = 0;
    private int bottomInset = 0;
    private ViewTreeObserver.OnGlobalLayoutListener layoutListener;

    // NativeActivity کتابخانه را با dlopen مستقیم (loadNativeCode) بار می‌کند و آن را در
    // فهرست کتابخانه‌های کلاس‌لودرِ ART ثبت نمی‌کند → متدهای native این کلاس resolve نمی‌شدند
    // (UnsatisfiedLinkError در لاگ). System.loadLibrary از خود کلاس، همان namespace را
    // fill می‌کند و چون قبل از onCreate اجرا می‌شود فقط یک نسخه از کتابخانه بار می‌شود.
    // نام باید با meta-data android.app.lib_name (نام کرت: mghb_gui) یکی باشد.
    static {
        try {
            System.loadLibrary("mghb_gui");
        } catch (UnsatisfiedLinkError e) {
            android.util.Log.e("mghb", "System.loadLibrary(mghb_gui) failed", e);
        }
    }

    // ----- native (تعریف در crates/gui/src/android/mod.rs) -----
    public static native void nativeOnResult(int req, int res, String uri);
    public static native void nativeCommitText(String text);
    public static native void nativeDeleteSurrounding(int before, int after);
    /** insetهای پنجره (پیکسل): بالا = نوار وضعیت/بریدگی صفحه، پایین = صفحه‌کلید/ناوبری */
    public static native void nativeInsets(int top, int bottom);
    /** اکتیویتی در حال destroy است → حلقهٔ رندر باید تمیز تمام شود (وگرنه ANR) */
    public static native void nativeDestroyed();
    /** اگر فریم‌ورک Back را از مسیر جاوا داد (fallback) → همان منطق ناوبری Rust */
    public static native void nativeBackPressed();

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        createImeView();
        installInsetListener();
    }

    // ----- Back از مسیر جاوا (معمولاً کلیدها به صف ورودی NativeActivity می‌روند؛ این fallback است) -----
    @Override
    public void onBackPressed() {
        try {
            nativeBackPressed();
        } catch (UnsatisfiedLinkError e) {
            super.onBackPressed();
        }
    }

    // ----- SAF: نتیجهٔ انتخاب/ایجاد سند -----
    @Override
    protected void onActivityResult(int req, int res, Intent data) {
        super.onActivityResult(req, res, data);
        String uri = (data == null || data.getData() == null) ? null : data.getData().toString();
        try {
            nativeOnResult(req, res, uri);
        } catch (UnsatisfiedLinkError e) {
            android.util.Log.e("mghb", "nativeOnResult not linked", e);
        }
    }

    // ----- IME: EditText مخفی که اتصال ورودی را خودمان می‌سازد -----
    private void createImeView() {
        imeView = new EditText(this) {
            @Override
            public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
                outAttrs.inputType = EditorInfo.TYPE_CLASS_TEXT
                        | EditorInfo.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
                outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN
                        | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
                outAttrs.initialSelStart = 0;
                outAttrs.initialSelEnd = 0;
                return new BaseInputConnection(this, true) {
                    @Override
                    public boolean commitText(CharSequence text, int newCursorPosition) {
                        if (text != null && text.length() > 0) {
                            nativeCommitText(text.toString());
                        }
                        return true;
                    }

                    @Override
                    public boolean setComposingText(CharSequence text, int newCursorPosition) {
                        // متن ترکیبیِ در حال تایپ را هم فوراً اعمال می‌کنیم (رفتار ساده و قابل پیش‌بینی)
                        if (text != null && text.length() > 0) {
                            nativeCommitText(text.toString());
                        }
                        return true;
                    }

                    @Override
                    public boolean finishComposingText() {
                        return true;
                    }

                    @Override
                    public boolean deleteSurroundingText(int before, int after) {
                        nativeDeleteSurrounding(before, after);
                        return true;
                    }

                    @Override
                    public boolean deleteSurroundingTextInCodePoints(int before, int after) {
                        nativeDeleteSurrounding(before, after);
                        return true;
                    }

                    @Override
                    public boolean sendKeyEvent(KeyEvent event) {
                        // کلیدهای فیزیکی/نرم‌افزاری (Enter، Backspace، حرکت) که به‌صورت KeyEvent می‌آیند
                        if (event.getAction() == KeyEvent.ACTION_DOWN) {
                            int c = event.getUnicodeChar();
                            if (c != 0) {
                                nativeCommitText(new String(Character.toChars(c)));
                            } else if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                                nativeDeleteSurrounding(1, 0);
                            } else if (event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                                    || event.getKeyCode() == KeyEvent.KEYCODE_NUMPAD_ENTER) {
                                nativeCommitText("\n");
                            }
                        }
                        return true;
                    }
                };
            }
        };
        // مهم: تا وقتی صفحه‌کلید را نمی‌خواهیم، EditText نباید فوکوس‌پذیر باشد.
        // وقتی تنها view فوکوس‌پذیرِ پنجره است، اندروید از ابتدا فوکوس را به آن می‌دهد و
        // رویدادهای کلید (از جمله Back) به مسیر IME می‌روند نه به صف ورودی NativeActivity
        // → رویداد هیچ‌وقت finish نمی‌شود → ANR (آزمون امولاتور). فوکوس فقط در showKeyboard.
        imeView.setFocusableInTouchMode(false);
        imeView.setFocusable(false);
        imeView.setVisibility(View.VISIBLE);
        imeView.setAlpha(0.01f);
        imeView.setWidth(1);
        imeView.setHeight(1);
        // روی گوشی‌های جدید content root یک FrameLayout است؛ EditText را در گوشهٔ پایین-راست می‌گذاریم
        try {
            ViewGroup root = (ViewGroup) getWindow().getDecorView().findViewById(android.R.id.content);
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(1, 1);
            lp.gravity = android.view.Gravity.BOTTOM | android.view.Gravity.END;
            root.addView(imeView, lp);
        } catch (Exception e) {
            android.util.Log.w("mghb", "ime view add failed", e);
        }
    }

    /** نمایش صفحه‌کلید (از Rust صدا زده می‌شود؛ باید در رشتهٔ جاوا باشد) */
    public void showKeyboard() {
        runOnUiThread(() -> {
            if (imeView == null) return;
            imeView.setFocusableInTouchMode(true);
            imeView.setFocusable(true);
            imeView.requestFocus();
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.restartInput(imeView);
                imm.showSoftInput(imeView, InputMethodManager.SHOW_IMPLICIT);
            }
        });
    }

    /** پنهان‌کردن صفحه‌کلید */
    public void hideKeyboard() {
        runOnUiThread(() -> {
            if (imeView == null) return;
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.hideSoftInputFromWindow(imeView.getWindowToken(), 0);
            }
            // فوکوس آزاد و غیرفوکوس‌پذیر → کلیدها دوباره به صف ورودی NativeActivity می‌روند
            imeView.clearFocus();
            imeView.setFocusable(false);
            imeView.setFocusableInTouchMode(false);
        });
    }

    // ----- insetهای پنجره (edge-to-edge): نوار وضعیت در بالا، صفحه‌کلید/ناوبری در پایین -----
    // پنجرهٔ NativeActivity زیر نوار وضعیت کشیده می‌شود (روی گوشی‌های با بریدگی/اندروید ۱۵ اجباری است)؛
    // بدون این insetها، نوار کرومِ برنامه زیر ساعت و آیکن‌های سیستم می‌رود.
    // insetها نسبت به خود پنجره محاسبه می‌شوند (نه مختصات نمایشگر).
    private void installInsetListener() {
        final View root = getWindow().getDecorView().getRootView();
        final Rect r = new Rect();
        final int[] loc = new int[2];
        layoutListener = () -> {
            root.getWindowVisibleDisplayFrame(r);
            root.getLocationOnScreen(loc);
            int top = r.top - loc[1];
            int bottom = root.getHeight() + loc[1] - r.bottom;
            if (top < 0) top = 0;
            if (bottom < 0) bottom = 0;
            // صفحه‌کلیدِ باز: بخشی که خیلی بلندتر از نوار ناوبری است را IME حساب نمی‌کنیم
            // فقط وقتی کل ارتفاع را می‌بلعد (گفت‌وگو/چرخش موقت) → صفر
            if (bottom > root.getHeight() * 3 / 4) bottom = 0;
            if (top != topInset || bottom != bottomInset) {
                topInset = top;
                bottomInset = bottom;
                try {
                    nativeInsets(top, bottom);
                } catch (UnsatisfiedLinkError ignored) {
                }
            }
        };
        root.getViewTreeObserver().addOnGlobalLayoutListener(layoutListener);
    }

    /** ارتفاع صفحه‌کلید + ناوبری (پیکسل) — برای jاوا‌های دیگر (استفادهٔ داخلی) */
    public int imeBottomInset() {
        return bottomInset;
    }

    @Override
    public void finish() {
        // glue (android-activity) بعد از بازگشت android_main بدون شرط finish() را صدا می‌زند.
        // در relaunch (تغییر پیکربندی: destroy → create) این یعنی کشتن اکتیویتیِ تازه
        // → برنامه بی‌پنجره می‌ماند (CI: FRAME_OK نیامد). در حالت relaunch نادیده می‌گیریم.
        if (isChangingConfigurations()) {
            android.util.Log.i("mghb", "finish() during relaunch ignored");
            return;
        }
        super.finish();
    }

    @Override
    protected void onDestroy() {
        // winit 0.30 رویداد onDestroy را به برنامه نمی‌رساند و حلقهٔ رندر تمام نمی‌شود؛
        // اما glue اندروید رشتهٔ UI را تا توقف رشتهٔ native بلاک می‌کند → ANR (تست امولاتور).
        // اول به Rust خبر می‌دهیم تا حلقه را ببندد، بعد super (که منتظر می‌ماند).
        try {
            nativeDestroyed();
        } catch (UnsatisfiedLinkError ignored) {
        }
        if (layoutListener != null) {
            View root = getWindow().getDecorView().getRootView();
            if (root.getViewTreeObserver().isAlive()) {
                root.getViewTreeObserver().removeOnGlobalLayoutListener(layoutListener);
            }
            layoutListener = null;
        }
        super.onDestroy();
    }

    /** بازکردن سند با SAF (از Rust با شرط MIME صدا زده می‌شود) */
    public void openDocument(String[] mimes) {
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            if (mimes != null && mimes.length > 0) {
                intent.putExtra(Intent.EXTRA_MIME_TYPES, mimes);
            }
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            try {
                startActivityForResult(intent, REQ_OPEN);
            } catch (Exception e) {
                android.util.Log.e("mghb", "openDocument failed", e);
                nativeOnResult(REQ_OPEN, 0, null);
            }
        });
    }

    /** ایجاد سند با SAF (مثلاً «خروجی.xlsx») */
    public void createDocument(String mime, String name) {
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType(mime == null ? "*/*" : mime);
            intent.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            if (name != null && !name.isEmpty()) {
                intent.putExtra(Intent.EXTRA_TITLE, name);
            }
            try {
                startActivityForResult(intent, REQ_CREATE);
            } catch (Exception e) {
                android.util.Log.e("mghb", "createDocument failed", e);
                nativeOnResult(REQ_CREATE, 0, null);
            }
        });
    }

    /** کلید بازگشت در صفحهٔ خانه → برنامه به پس‌زمینه می‌رود (مثل Home).
     *  finish() نکنیم: onDestroy روی رشتهٔ UI تا توقف رشتهٔ native بلاک می‌کند و چون
     *  winit 0.30 حلقه را روی Destroy نمی‌بندد → ANR («برنامه پاسخ نمی‌دهد»). */
    public void finishApp() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    /** پیام خطای راه‌اندازی (از Rust صدا زده می‌شود) — هیچ شکست بی‌صدی نداریم */
    public void showError(final String msg) {
        runOnUiThread(() -> {
            try {
                android.app.AlertDialog d = new android.app.AlertDialog.Builder(this)
                        .setTitle("خطای راه‌اندازی — مغایرت‌گیری هوشمند بانکی")
                        .setMessage(msg == null ? "خطای نامشخص" : msg)
                        .setCancelable(false)
                        // پایان سریع بدون onDestroy (همان مسیر ANR) — برنامه به‌هرحال اجرا نشده
                        .setPositiveButton("بستن برنامه", (di, which) -> {
                            di.dismiss();
                            android.os.Process.killProcess(android.os.Process.myPid());
                            System.exit(2);
                        })
                        .create();
                d.show();
                d.getWindow().getDecorView().setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
            } catch (Exception e) {
                android.util.Log.e("mghb", "showError failed", e);
            }
        });
    }
}
