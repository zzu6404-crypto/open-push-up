package de.openpushup.app;

import android.content.Context;
import android.content.SharedPreferences;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;

/** Receives the current day's numbers from the web app and pushes them to the home screen widget. */
@CapacitorPlugin(name = "OpenPushUpWidget")
public class OpenPushUpWidgetPlugin extends Plugin {

    @PluginMethod
    public void update(PluginCall call) {
        Context context = getContext();
        SharedPreferences prefs = context.getSharedPreferences(OpenPushUpWidgetProvider.PREFS, Context.MODE_PRIVATE);
        SharedPreferences.Editor editor = prefs.edit();
        editor.putString("startDate", call.getString("startDate", ""));
        editor.putString("exerciseName", call.getString("exerciseName", "Liegestütze"));
        editor.putBoolean("proofMode", Boolean.TRUE.equals(call.getBoolean("proofMode", false)));
        editor.putString("today", call.getString("today", ""));
        editor.putInt("dayNumber", call.getInt("dayNumber", 0));
        editor.putInt("target", call.getInt("target", 0));
        editor.putInt("done", call.getInt("done", 0));
        editor.putBoolean("completed", Boolean.TRUE.equals(call.getBoolean("completed", false)));
        editor.putBoolean("ended", Boolean.TRUE.equals(call.getBoolean("ended", false)));
        editor.putInt("streak", call.getInt("streak", 0));
        editor.putBoolean("jokerFree", Boolean.TRUE.equals(call.getBoolean("jokerFree", false)));
        editor.apply();
        OpenPushUpWidgetProvider.updateAll(context);
        call.resolve();
    }
}
