package dev.rustnative.phone;

import android.content.Context;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.TextView;
import androidx.recyclerview.widget.DefaultItemAnimator;
import androidx.recyclerview.widget.DiffUtil;
import androidx.recyclerview.widget.LinearLayoutManager;
import androidx.recyclerview.widget.RecyclerView;
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** Rows in a recycler view. A row's views are made when it first scrolls into sight. */
final class ListElement extends Element {
  private static final int HEADER = 0;
  private static final int ROW = 1;
  private static final int FOOTER = 2;

  private static final class Item {
    final int type;
    final int id;
    final String title;
    final int position;
    final int count;

    Item(int type, int id, String title, int position, int count) {
      this.type = type;
      this.id = id;
      this.title = title;
      this.position = position;
      this.count = count;
    }
  }

  private static final class Holder extends RecyclerView.ViewHolder {
    Holder(View view) {
      super(view);
    }
  }

  private final SwipeRefreshLayout root;
  private final RecyclerView recycler;
  private final Adapter adapter = new Adapter();
  private List<Item> items = new ArrayList<>();
  private int[] sections = new int[0];

  ListElement(Host host, int id) {
    super(host, id);
    growth = "fill";
    Context context = host.context();
    root = new SwipeRefreshLayout(context);
    root.setEnabled(false);
    root.setOnRefreshListener(() -> Native.send(id, Native.REFRESH));
    recycler = new RecyclerView(context);
    recycler.setLayoutManager(new LinearLayoutManager(context));
    recycler.setClipToPadding(false);
    DefaultItemAnimator animator = new DefaultItemAnimator();
    animator.setSupportsChangeAnimations(false);
    recycler.setItemAnimator(animator);
    recycler.setAdapter(adapter);
    int side = Palette.dp(context, 16);
    recycler.setPadding(side, 0, side, side);
    root.addView(recycler);
  }

  void inset(int top, int bottom) {
    int side = Palette.dp(host.context(), 16);
    recycler.setPadding(side, top, side, bottom + side);
    root.setProgressViewOffset(false, top, top + 4 * side);
  }

  /** Remember the described rows until {@link #commit}. */
  void setSections(int[] flat) {
    sections = flat;
  }

  /** Animate to the described rows. Each section is its id, its row count and its row ids. */
  void commit() {
    List<Item> next = new ArrayList<>();
    for (int i = 0; i < sections.length; ) {
      int section = sections[i++];
      int count = sections[i++];
      SectionElement titles = (SectionElement) host.get(section);
      if (!titles.header.isEmpty()) {
        next.add(new Item(HEADER, section, titles.header, 0, 0));
      }
      for (int row = 0; row < count; row++) {
        next.add(new Item(ROW, sections[i++], "", row, count));
      }
      if (!titles.footer.isEmpty()) {
        next.add(new Item(FOOTER, section, titles.footer, 0, 0));
      }
    }
    List<Item> old = items;
    DiffUtil.DiffResult changes =
        DiffUtil.calculateDiff(
            new DiffUtil.Callback() {
              @Override
              public int getOldListSize() {
                return old.size();
              }

              @Override
              public int getNewListSize() {
                return next.size();
              }

              @Override
              public boolean areItemsTheSame(int before, int after) {
                Item a = old.get(before);
                Item b = next.get(after);
                return a.id == b.id && a.type == b.type;
              }

              @Override
              public boolean areContentsTheSame(int before, int after) {
                Item a = old.get(before);
                Item b = next.get(after);
                return a.title.equals(b.title) && a.position == b.position && a.count == b.count;
              }
            });
    items = next;
    changes.dispatchUpdatesTo(adapter);
  }

  @Override
  View view() {
    return root;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    boolean refreshes = !props.isNull("refreshing");
    root.setEnabled(refreshes);
    root.setRefreshing(refreshes && props.getBoolean("refreshing"));
  }

  private final class Adapter extends RecyclerView.Adapter<Holder> {
    @Override
    public int getItemCount() {
      return items.size();
    }

    @Override
    public int getItemViewType(int position) {
      return items.get(position).type;
    }

    @Override
    public Holder onCreateViewHolder(ViewGroup parent, int type) {
      Context context = parent.getContext();
      View view;
      if (type == ROW) {
        view = new FrameLayout(context);
      } else {
        TextView title = new TextView(context);
        Palette.textStyle(title, type == HEADER ? "callout" : "caption", type == HEADER ? "medium" : null);
        title.setTextColor(Palette.color(context, "secondary"));
        int side = Palette.dp(context, 16);
        title.setPadding(
            side, Palette.dp(context, type == HEADER ? 24 : 8), side, Palette.dp(context, 8));
        view = title;
      }
      RecyclerView.LayoutParams params =
          new RecyclerView.LayoutParams(
              RecyclerView.LayoutParams.MATCH_PARENT, RecyclerView.LayoutParams.WRAP_CONTENT);
      params.bottomMargin = type == ROW ? Palette.dp(context, 2) : 0;
      view.setLayoutParams(params);
      return new Holder(view);
    }

    @Override
    public void onBindViewHolder(Holder holder, int position) {
      Item item = items.get(position);
      if (item.type != ROW) {
        ((TextView) holder.itemView).setText(item.title);
        return;
      }
      if (host.get(item.id) == null) {
        Native.mount(item.id);
      }
      FrameLayout frame = (FrameLayout) holder.itemView;
      RowElement row = (RowElement) host.get(item.id);
      if (row == null) {
        frame.removeAllViews();
        return;
      }
      if (row.view().getParent() != frame) {
        frame.removeAllViews();
        Element.detach(row.view());
        frame.addView(row.view());
      }
      row.place(item.position, item.count);
    }
  }
}
