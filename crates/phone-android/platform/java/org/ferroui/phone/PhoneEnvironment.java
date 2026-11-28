package org.ferroui.phone;

import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.res.Configuration;
import android.app.Activity;
import android.graphics.Point;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.os.BatteryManager;
import android.os.PowerManager;
import android.view.Display;
import org.json.JSONObject;

final class PhoneEnvironment {
    private PhoneEnvironment() {}
    static void observe(Context context, JSONObject state) {
        observeDisplay(context, state);
        try {
            Intent battery = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
            if (battery != null) {
                int level = battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
                int scale = battery.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
                if (level >= 0 && scale > 0) PhoneJson.put(state, "battery_percent", Math.min(100, (int)(100L * level / scale)));
                int status = battery.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_UNKNOWN);
                if (status != BatteryManager.BATTERY_STATUS_UNKNOWN)
                    PhoneJson.put(state, "charging", status == BatteryManager.BATTERY_STATUS_CHARGING
                            || status == BatteryManager.BATTERY_STATUS_FULL);
                int plugged = battery.getIntExtra(BatteryManager.EXTRA_PLUGGED, -1);
                if (plugged >= 0) PhoneJson.put(state, "external_power", plugged != 0);
            }
        } catch (RuntimeException unavailable) { /* Keep unavailable facts absent. */ }
        try {
            PowerManager power = context.getSystemService(PowerManager.class);
            if (power != null) PhoneJson.put(state, "power_saver", power.isPowerSaveMode());
        } catch (RuntimeException unavailable) {}
        try {
            ConnectivityManager connectivity = context.getSystemService(ConnectivityManager.class);
            if (connectivity != null) {
                Network active = connectivity.getActiveNetwork();
                NetworkCapabilities capabilities = active == null ? null : connectivity.getNetworkCapabilities(active);
                PhoneJson.put(state, "online", capabilities != null
                        && capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                        && capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED));
            }
        } catch (RuntimeException unavailable) {}
    }

    @SuppressWarnings("deprecation")
    private static void observeDisplay(Context context, JSONObject state) {
        try {
            Activity activity = context instanceof Activity ? (Activity) context : PhoneActivity.foreground();
            Context source = activity != null ? activity : context;
            Configuration config = source.getResources().getConfiguration();
            int mode = config.uiMode & Configuration.UI_MODE_TYPE_MASK;
            if (mode == Configuration.UI_MODE_TYPE_NORMAL && config.touchscreen == Configuration.TOUCHSCREEN_FINGER)
                PhoneJson.put(state, "display_is_handheld", true);
            else if (mode != Configuration.UI_MODE_TYPE_UNDEFINED && mode != Configuration.UI_MODE_TYPE_NORMAL)
                PhoneJson.put(state, "display_is_handheld", false);
            if (activity == null) return;
            Display display = activity.getWindowManager().getDefaultDisplay();
            if (display == null || !display.isValid()) return;
            Point size = new Point();
            display.getRealSize(size);
            String orientation = PhoneDisplayGeometry.orientation(display.getRotation(), size.x, size.y);
            if (orientation != null) PhoneJson.put(state, "display_orientation", orientation);
        } catch (RuntimeException unavailable) { /* Removed or unavailable displays remain unknown. */ }
    }
}
