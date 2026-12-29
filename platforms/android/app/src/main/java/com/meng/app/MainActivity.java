package com.meng.app;

import android.app.Activity;
import android.os.Bundle;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A small real Android host for the Rust Meng Core bridge. */
public final class MainActivity extends Activity {
    private TextView status;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        int padding = Math.round(16 * getResources().getDisplayMetrics().density);
        layout.setPadding(padding, padding, padding, padding);

        TextView title = new TextView(this);
        title.setText(R.string.title);
        title.setTextSize(24);
        layout.addView(title);

        status = new TextView(this);
        status.setText(R.string.initial_status);
        status.setPadding(0, padding, 0, padding);
        layout.addView(status);

        Button check = new Button(this);
        check.setText(R.string.check_button);
        check.setOnClickListener(view -> runCoreCheck());
        layout.addView(check);

        setContentView(layout);
    }

    private void runCoreCheck() {
        try {
            // Load the Rust dependency before the C++ JNI wrapper.
            System.loadLibrary("meng_android");
            System.loadLibrary("meng_host");

            String version = nativeCoreApiVersion();
            if (version == null) {
                throw new UnsatisfiedLinkError("Rust returned an empty API version");
            }
            int manifestStatus = nativeCheckDemoManifest();
            String manifestText;
            switch (manifestStatus) {
                case 1:
                    manifestText = getString(R.string.manifest_compatible);
                    break;
                case 0:
                    manifestText = getString(R.string.manifest_incompatible);
                    break;
                default:
                    manifestText = getString(R.string.manifest_error);
                    break;
            }
            status.setText(getString(R.string.version_format, version) + "\n" + manifestText);
        } catch (UnsatisfiedLinkError error) {
            status.setText(getString(
                    R.string.native_error,
                    String.valueOf(error.getMessage())
            ));
        }
    }

    private native String nativeCoreApiVersion();

    private native int nativeCheckDemoManifest();
}
