package de.openpushup.app;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.content.SharedPreferences;
import android.widget.RemoteViews;

/** Compact widget (2x1): today's status and progress at a glance. */
public class OpenPushUpCompactWidgetProvider extends AppWidgetProvider {

    @Override
    public void onUpdate(Context context, AppWidgetManager appWidgetManager, int[] appWidgetIds) {
        updateAll(context);
    }

    public static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = WidgetSupport.widgetIds(context, OpenPushUpCompactWidgetProvider.class);
        if (ids.length == 0) {
            return;
        }
        SharedPreferences prefs = WidgetSupport.prefs(context);
        for (int id : ids) {
            manager.updateAppWidget(id, build(context, prefs));
        }
    }

    private static RemoteViews build(Context context, SharedPreferences prefs) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_open_push_up_compact);

        int day = prefs.getInt("dayNumber", 0);
        int target = prefs.getInt("target", 0);
        int done = prefs.getInt("done", 0);
        boolean completed = prefs.getBoolean("completed", false);
        boolean ended = prefs.getBoolean("ended", false);

        if (ended) {
            views.setTextViewText(R.id.compact_title, "JAHR VOLLBRACHT");
            views.setTextViewText(R.id.compact_status, "FERTIG");
            views.setTextColor(R.id.compact_status, WidgetSupport.COLOR_ACCENT);
            views.setTextViewText(R.id.compact_value, "365 / 365");
            views.setTextColor(R.id.compact_value, WidgetSupport.COLOR_ACCENT);
            views.setProgressBar(R.id.compact_progress_bar, 100, 100, false);
        } else if (day < 1) {
            views.setTextViewText(R.id.compact_title, "OPEN PUSH-UP");
            views.setTextViewText(R.id.compact_status, "BEREIT");
            views.setTextColor(R.id.compact_status, WidgetSupport.COLOR_ACCENT);
            views.setTextViewText(R.id.compact_value, "Tag 1");
            views.setTextColor(R.id.compact_value, WidgetSupport.COLOR_TEXT);
            views.setProgressBar(R.id.compact_progress_bar, 100, 0, false);
        } else {
            views.setTextViewText(R.id.compact_title, "HEUTE · TAG " + day);
            views.setTextViewText(R.id.compact_value, done + " / " + target);
            views.setTextColor(R.id.compact_value, completed ? WidgetSupport.COLOR_ACCENT : WidgetSupport.COLOR_TEXT);
            views.setProgressBar(R.id.compact_progress_bar, 100, completed ? 100 : WidgetSupport.percent(done, target), false);

            if (completed) {
                views.setTextViewText(R.id.compact_status, "FERTIG");
                views.setTextColor(R.id.compact_status, WidgetSupport.COLOR_ACCENT);
            } else if (done > 0) {
                views.setTextViewText(R.id.compact_status, "NOCH " + Math.max(0, target - done));
                views.setTextColor(R.id.compact_status, WidgetSupport.COLOR_AMBER);
            } else {
                views.setTextViewText(R.id.compact_status, "OFFEN");
                views.setTextColor(R.id.compact_status, WidgetSupport.COLOR_DIM);
            }
        }

        WidgetSupport.bindTap(context, views, R.id.compact_root);
        return views;
    }
}
