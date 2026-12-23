package io.github.jwmasekre.fallout2d20;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * The parts of the app that only Java can ask Android for: the on-screen
 * keyboard, the file pickers and how much of the screen the system bars and
 * the keyboard cover. Everything else is Rust (crates/app/src/android.rs),
 * which draws the whole window.
 */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("fallout_2d20");
    }

    private static final int PICK = 1;
    private static final int SAVE = 2;

    // KEY_*: keep the same as android.rs
    private static final int KEY_BACKSPACE = 1;
    private static final int KEY_DELETE = 2;
    private static final int KEY_ENTER = 3;
    private static final int KEY_BACK = 4;

    private static native void onTyped(String text);
    private static native void onKey(int key);
    private static native void onInsets(int left, int top, int right, int bottom);
    /** `path` is the app's own copy, null when it went wrong. */
    private static native void onPicked(String key, String path, String error);
    private static native void onSaved(String message);

    private Typing typing;
    private String pickKey = "";
    private String savePath = "";
    private WifiManager.MulticastLock lanLock;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) {
            pickKey = state.getString("pickKey", "");
            savePath = state.getString("savePath", "");
        }
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        }
        typing = new Typing(this);
        addContentView(typing, new ViewGroup.LayoutParams(1, 1));
        final View decor = getWindow().getDecorView();
        decor.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                if (Build.VERSION.SDK_INT >= 30) {
                    android.graphics.Insets i = insets.getInsets(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                    onInsets(i.left, i.top, i.right, i.bottom);
                    // it came up after the text box had already lost the focus
                    if (insets.isVisible(WindowInsets.Type.ime()) && !typing.wanted) {
                        keyboard(false);
                    }
                } else {
                    onInsets(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                            insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
                }
                return v.onApplyWindowInsets(insets);
            }
        });
        decor.requestApplyInsets();
        // back goes to the page before, like Escape. Before Android 13 it's a
        // key press, which goes to Rust's window library and gets lost there.
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                    new android.window.OnBackInvokedCallback() {
                        @Override
                        public void onBackInvoked() {
                            onKey(KEY_BACK);
                        }
                    });
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putString("pickKey", pickKey);
        state.putString("savePath", savePath);
    }

    // ---------------------------------------------------------- called by Rust

    public void keyboard(final boolean show) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                typing.wanted = show;
                typing.setFocusable(show);
                typing.setFocusableInTouchMode(show);
                if (show) {
                    typing.requestFocus();
                    imm.restartInput(typing);
                    imm.showSoftInput(typing, 0);
                } else {
                    imm.hideSoftInputFromWindow(typing.getWindowToken(), 0);
                }
            }
        });
    }

    public void pickFile(final String key) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                pickKey = key;
                Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                i.addCategory(Intent.CATEGORY_OPENABLE);
                // .db files have no agreed type, so offer everything
                i.setType("*/*");
                try {
                    startActivityForResult(i, PICK);
                } catch (RuntimeException e) {
                    onPicked(key, null, "this phone has no file picker");
                }
            }
        });
    }

    /** Offers a file the app has written to a place the player chooses. */
    public void saveFile(final String path, final String mime) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                savePath = path;
                Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                i.addCategory(Intent.CATEGORY_OPENABLE);
                i.setType(mime);
                i.putExtra(Intent.EXTRA_TITLE, new File(path).getName());
                try {
                    startActivityForResult(i, SAVE);
                } catch (RuntimeException e) {
                    onSaved("this phone has no file picker");
                }
            }
        });
    }

    public void background() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                moveTaskToBack(true);
            }
        });
    }

    /** Some phones drop broadcasts (finding hosted games) without this. */
    public void lan(final boolean on) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (lanLock == null) {
                    WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
                    if (wifi == null) {
                        return;
                    }
                    lanLock = wifi.createMulticastLock("fallout_2d20");
                    lanLock.setReferenceCounted(false);
                }
                if (on) {
                    lanLock.acquire();
                } else {
                    lanLock.release();
                }
            }
        });
    }

    // ----------------------------------------------------------------- files

    @Override
    protected void onActivityResult(final int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        final Uri uri = result == Activity.RESULT_OK && data != null ? data.getData() : null;
        if (uri == null) {
            return;
        }
        final String key = pickKey;
        final String from = savePath;
        new Thread(new Runnable() {
            @Override
            public void run() {
                if (request == PICK) {
                    try {
                        onPicked(key, copyIn(uri).getAbsolutePath(), null);
                    } catch (Exception e) {
                        onPicked(key, null, "could not read the file: " + e.getMessage());
                    }
                } else if (request == SAVE) {
                    try {
                        copyOut(new File(from), uri);
                        onSaved("saved " + nameOf(uri, new File(from).getName()));
                    } catch (Exception e) {
                        onSaved("could not save: " + e.getMessage());
                    }
                }
            }
        }).start();
    }

    private String nameOf(Uri uri, String otherwise) {
        try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && c.getString(0) != null) {
                return c.getString(0);
            }
        } catch (RuntimeException e) {
            // not every place can say
        }
        return otherwise;
    }

    private File copyIn(Uri uri) throws Exception {
        File dir = new File(getCacheDir(), "picked");
        dir.mkdirs();
        // the name is only shown, so keep it from being a path
        File to = new File(dir, nameOf(uri, "file").replaceAll("[^A-Za-z0-9._ -]", "_").replaceAll("^\\.+", "_"));
        ContentResolver r = getContentResolver();
        try (InputStream in = r.openInputStream(uri); OutputStream out = new FileOutputStream(to)) {
            copy(in, out);
        }
        return to;
    }

    private void copyOut(File from, Uri uri) throws Exception {
        try (InputStream in = new FileInputStream(from); OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
            copy(in, out);
        }
    }

    private static void copy(InputStream in, OutputStream out) throws Exception {
        if (in == null || out == null) {
            throw new java.io.IOException("no access to it");
        }
        byte[] buffer = new byte[65536];
        int n;
        while ((n = in.read(buffer)) > 0) {
            out.write(buffer, 0, n);
        }
    }

    // ---------------------------------------------------------------- typing

    /** An invisible view for the keyboard to type into; Rust gets the text. */
    private static class Typing extends View {
        /** A text box has the focus. Otherwise there's nothing to type into, or
         * Android would bring the keyboard along when the app comes back. */
        boolean wanted = false;

        Typing(Context context) {
            super(context);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return wanted;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            if (!wanted) {
                return null;
            }
            // plain letters as they're typed: no suggestions that rewrite what
            // Rust already has
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                    | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
            info.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_ACTION_DONE;
            return new Connection(this);
        }
    }

    private static class Connection extends BaseInputConnection {
        /** What the keyboard is still changing (voice, other alphabets). */
        private String composing = "";

        Connection(View view) {
            super(view, false);
        }

        private void become(String text) {
            int same = 0;
            while (same < composing.length() && same < text.length() && composing.charAt(same) == text.charAt(same)) {
                same++;
            }
            if (same > 0 && Character.isHighSurrogate(text.charAt(same - 1))) {
                same--;
            }
            for (int n = composing.codePointCount(same, composing.length()); n > 0; n--) {
                onKey(KEY_BACKSPACE);
            }
            if (same < text.length()) {
                onTyped(text.substring(same));
            }
            composing = text;
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            become(text.toString());
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            String s = text.toString();
            if (composing.isEmpty() && s.equals("\n")) {
                onKey(KEY_ENTER);
                return true;
            }
            become(s);
            composing = "";
            return true;
        }

        @Override
        public boolean finishComposingText() {
            composing = "";
            return true;
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            for (int i = 0; i < before; i++) {
                onKey(KEY_BACKSPACE);
            }
            for (int i = 0; i < after; i++) {
                onKey(KEY_DELETE);
            }
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            onKey(KEY_ENTER);
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() != KeyEvent.ACTION_DOWN) {
                return true;
            }
            switch (event.getKeyCode()) {
                case KeyEvent.KEYCODE_DEL:
                    onKey(KEY_BACKSPACE);
                    break;
                case KeyEvent.KEYCODE_FORWARD_DEL:
                    onKey(KEY_DELETE);
                    break;
                case KeyEvent.KEYCODE_ENTER:
                case KeyEvent.KEYCODE_NUMPAD_ENTER:
                    onKey(KEY_ENTER);
                    break;
                default:
                    int c = event.getUnicodeChar();
                    if (c > 0) {
                        onTyped(new String(Character.toChars(c)));
                    }
            }
            return true;
        }
    }
}
