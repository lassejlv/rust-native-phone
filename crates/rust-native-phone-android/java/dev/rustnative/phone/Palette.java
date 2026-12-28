package dev.rustnative.phone;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.util.TypedValue;
import android.view.View;
import android.widget.TextView;
import androidx.appcompat.content.res.AppCompatResources;
import com.google.android.material.R;
import com.google.android.material.color.MaterialColors;

/** Colors, text styles and icons from the app's Material theme. */
final class Palette {
  private Palette() {}

  static int dp(Context context, double points) {
    return (int)
        Math.round(
            TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP,
                (float) points,
                context.getResources().getDisplayMetrics()));
  }

  static int attr(Context context, int attr) {
    return MaterialColors.getColor(context, attr, Color.TRANSPARENT);
  }

  static int color(Context context, String name) {
    switch (name) {
      case "primary":
        return attr(context, R.attr.colorOnSurface);
      case "secondary":
        return attr(context, R.attr.colorOnSurfaceVariant);
      case "tertiary":
        return attr(context, R.attr.colorOutline);
      case "accent":
        return attr(context, androidx.appcompat.R.attr.colorPrimary);
      case "on_accent":
        return attr(context, R.attr.colorOnPrimary);
      case "destructive":
        return attr(context, androidx.appcompat.R.attr.colorError);
      case "background":
        return attr(context, R.attr.colorSurface);
      case "surface":
        return attr(context, R.attr.colorSurfaceContainer);
      case "clear":
        return Color.TRANSPARENT;
      default:
        int slash = name.indexOf('/');
        return Color.parseColor(isDark(context) ? name.substring(slash + 1) : name.substring(0, slash));
    }
  }

  private static boolean isDark(Context context) {
    int mode = context.getResources().getConfiguration().uiMode;
    return (mode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
  }

  static void textStyle(TextView view, String style, String weight) {
    int appearance;
    switch (style) {
      case "display":
        appearance = R.style.TextAppearance_Material3_HeadlineLarge;
        break;
      case "title":
        appearance = R.style.TextAppearance_Material3_TitleLarge;
        break;
      case "headline":
        appearance = R.style.TextAppearance_Material3_TitleMedium;
        break;
      case "callout":
        appearance = R.style.TextAppearance_Material3_BodyMedium;
        break;
      case "caption":
        appearance = R.style.TextAppearance_Material3_BodySmall;
        break;
      default:
        appearance = R.style.TextAppearance_Material3_BodyLarge;
    }
    view.setTextAppearance(appearance);
    if (weight != null) {
      view.setTypeface(typeface(weight));
    }
  }

  static Typeface typeface(String weight) {
    int thickness;
    switch (weight) {
      case "medium":
        thickness = 500;
        break;
      case "semibold":
        thickness = 600;
        break;
      case "bold":
        thickness = 700;
        break;
      default:
        thickness = 400;
    }
    return Typeface.create(Typeface.DEFAULT, thickness, false);
  }

  static Drawable icon(Context context, String name) {
    int resource =
        context.getResources().getIdentifier(name, "drawable", context.getPackageName());
    return resource == 0 ? null : AppCompatResources.getDrawable(context, resource);
  }

  static Drawable ripple(View view) {
    TypedValue value = new TypedValue();
    view.getContext()
        .getTheme()
        .resolveAttribute(android.R.attr.selectableItemBackground, value, true);
    return AppCompatResources.getDrawable(view.getContext(), value.resourceId);
  }
}
