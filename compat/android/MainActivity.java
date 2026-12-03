package org.rowser.compat;
import android.app.*;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.content.Intent;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.text.TextWatcher;
import android.text.Editable;
import android.graphics.Color;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.text.TextUtils;
import android.net.Uri;
import android.content.Context;
import android.view.*;
import android.view.inputmethod.*;
import android.widget.*;
import android.webkit.*;
import android.net.http.SslError;
import org.json.*;
import java.util.*;

public final class MainActivity extends Activity {
    static { System.loadLibrary("rowser_core"); }
    private static native String nativeCommand(String command,int id,String value);
    private static native boolean nativeAllowed(String value);
    private final Map<Integer,WebView> views=new LinkedHashMap<>();
    private final Map<Integer,String> lastUrls=new HashMap<>(),lastTitles=new HashMap<>();
    private boolean webOnly=true;
    private int active=0;
    private static final int PAPER=0xfffafbfc, INK=0xff18232f, MUTED=0xff64748b, FIELD=0xffedf1f5, ACCENT=0xff186b91;
    private LinearLayout toolbar;
    private ChromeButton back,go,tabCount,overflow;
    private String addressUrl="";
    private boolean changingFocus=false;
    private int shownCount=0;
    private FrameLayout content;
    private EditText address;
    private ProgressBar progress;
    private boolean destroyed=false;
    private LinearLayout findPanel;
    private EditText findInput;
    private TextView findStatus;
    private WebView findTarget;
    private final Handler uiHandler=new Handler(Looper.getMainLooper());
    private Runnable pendingFind;
    private JSONObject command(String name,int id,String value){
        try {
            String result=nativeCommand(name,id,value==null?"":value);
            if(result==null)throw new IllegalStateException("Rust controller unavailable");
            JSONObject obj=new JSONObject(result);
            if(!obj.isNull("error"))Toast.makeText(this,obj.optString("error"),Toast.LENGTH_SHORT).show();
            return obj;
        }catch(Exception e){throw new IllegalStateException("Rust controller error",e);}
    }
    private int dp(int value){return Math.round(value*getResources().getDisplayMetrics().density);}
    private GradientDrawable shape(int color,int radius){
        GradientDrawable d=new GradientDrawable();d.setColor(color);d.setCornerRadius(dp(radius));return d;
    }
    private RippleDrawable ripple(int fill,int radius){
        return new RippleDrawable(ColorStateList.valueOf(0x24186b91),shape(fill,radius),shape(Color.WHITE,radius));
    }
    // Draw only the tiny native toolbar glyphs; no icon fonts, images or new libraries.
    private final class ChromeButton extends Button{
        private final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path=new Path();
        private String glyph;
        private int count=1;
        ChromeButton(String glyph,String label,Runnable action){
            super(MainActivity.this);this.glyph=glyph;
            setContentDescription(label);setTooltipText(label);setMinWidth(0);setMinimumWidth(0);
            setMinHeight(0);setMinimumHeight(0);setPadding(0,0,0,0);
            setBackground(ripple(Color.TRANSPARENT,24));setStateListAnimator(null);
            setOnClickListener(v->action.run());
        }
        void setGlyph(String value,String label){
            if(!glyph.equals(value)){glyph=value;invalidate();}
            setContentDescription(label);setTooltipText(label);
        }
        void setCount(int value){
            if(count!=value){count=value;invalidate();}
            setContentDescription("Вкладки: "+value);setTooltipText("Вкладки: "+value);
        }
        @Override protected void onDraw(Canvas c){
            c.save();float unit=dp(24)/24f;
            c.translate((getWidth()-24*unit)/2f,(getHeight()-24*unit)/2f);c.scale(unit,unit);
            pen.setColor(isEnabled()?INK:0xffacb7c3);pen.setStyle(Paint.Style.STROKE);
            pen.setStrokeWidth(1.8f);pen.setStrokeCap(Paint.Cap.ROUND);pen.setStrokeJoin(Paint.Join.ROUND);
            path.reset();
            switch(glyph){
                case "back":path.moveTo(14.5f,5.5f);path.lineTo(8,12);path.lineTo(14.5f,18.5f);c.drawPath(path,pen);break;
                case "go":c.drawLine(4,12,19,12,pen);path.moveTo(13,6);path.lineTo(19,12);path.lineTo(13,18);c.drawPath(path,pen);break;
                case "reload":c.drawArc(4,4,20,20,40,295,false,pen);path.moveTo(19,3.8f);path.lineTo(19.6f,10);path.lineTo(13.5f,9.7f);c.drawPath(path,pen);break;
                case "tabs":c.drawRoundRect(4,4,20,20,4,4,pen);pen.setStyle(Paint.Style.FILL);pen.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));pen.setTextSize(11);pen.setTextAlign(Paint.Align.CENTER);c.drawText(Integer.toString(count),12,16,pen);break;
                case "more":pen.setStyle(Paint.Style.FILL);for(int y=6;y<=18;y+=6)c.drawCircle(12,y,1.5f,pen);break;
                case "close":c.drawLine(7,7,17,17,pen);c.drawLine(17,7,7,17,pen);break;
                case "up":path.moveTo(6,15);path.lineTo(12,9);path.lineTo(18,15);c.drawPath(path,pen);break;
                case "down":path.moveTo(6,9);path.lineTo(12,15);path.lineTo(18,9);c.drawPath(path,pen);break;
            }
            c.restore();
        }
    }
    private ChromeButton icon(String glyph,String label,Runnable action){return new ChromeButton(glyph,label,action);}
    private TextView label(String value,int sp,int color){
        TextView t=new TextView(this);t.setText(value);t.setTextSize(sp);t.setTextColor(color);return t;
    }
    private void updateAddress(){
        String display=addressUrl;
        if(!address.hasFocus()&&!addressUrl.isEmpty()){
            Uri u=Uri.parse(addressUrl);String host=u.getHost();
            if(host!=null){
                // Always distinguish unencrypted HTTP. Full URL is available on tap.
                display=("http".equals(u.getScheme())?"http://":"")+host+(u.getPort()!=-1?":"+u.getPort():"");
            }
        }
        if(!display.contentEquals(address.getText()))address.setText(display);
    }
    private void showAddress(String url){
        addressUrl=url==null?"":url;
        if(!address.hasFocus())updateAddress();
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        getWindow().setStatusBarColor(PAPER);getWindow().setNavigationBarColor(PAPER);
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        WebView.setWebContentsDebuggingEnabled(false);
        LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);root.setBackgroundColor(PAPER);
        root.setFocusableInTouchMode(true);
        toolbar=new LinearLayout(this);toolbar.setGravity(Gravity.CENTER_VERTICAL);toolbar.setPadding(dp(4),0,dp(4),0);
        back=icon("back","Назад",()->{WebView w=current();if(w!=null&&w.canGoBack())w.goBack();});
        back.setId(0x1020104);
        toolbar.addView(back,new LinearLayout.LayoutParams(dp(48),dp(48)));
        LinearLayout field=new LinearLayout(this);field.setOrientation(LinearLayout.HORIZONTAL);field.setGravity(Gravity.CENTER_VERTICAL);field.setBackground(shape(FIELD,24));
        address=new EditText(this);address.setId(0x1020101);address.setSingleLine(true);address.setTextSize(15);
        address.setTextColor(INK);address.setHintTextColor(MUTED);address.setHint("Поиск или адрес");
        address.setBackgroundColor(Color.TRANSPARENT);address.setPadding(dp(14),0,dp(2),0);
        address.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        address.setImeOptions(EditorInfo.IME_ACTION_GO|EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        address.setSelectAllOnFocus(true);address.setEllipsize(TextUtils.TruncateAt.END);
        address.setOnEditorActionListener((v,action,event)->{
            if(action==EditorInfo.IME_ACTION_GO||(event!=null&&event.getKeyCode()==KeyEvent.KEYCODE_ENTER&&event.getAction()==KeyEvent.ACTION_UP)){navigate();return true;}return false;
        });
        field.addView(address,new LinearLayout.LayoutParams(0,dp(46),1));
        go=icon("reload","Обновить",()->{if(address.hasFocus())navigate();else{WebView w=current();if(w!=null)w.reload();}});
        go.setId(0x1020102);field.addView(go,new LinearLayout.LayoutParams(dp(44),dp(46)));
        LinearLayout.LayoutParams fieldParams=new LinearLayout.LayoutParams(0,dp(46),1);fieldParams.setMargins(0,0,dp(2),0);toolbar.addView(field,fieldParams);
        tabCount=icon("tabs","Вкладки",this::showTabs);tabCount.setId(0x1020106);
        tabCount.setOnLongClickListener(v->{apply(command("new",0,""),true);return true;});
        overflow=icon("more","Меню",this::menu);overflow.setId(0x1020107);
        toolbar.addView(tabCount,new LinearLayout.LayoutParams(dp(48),dp(48)));
        toolbar.addView(overflow,new LinearLayout.LayoutParams(dp(44),dp(48)));
        address.setOnFocusChangeListener((v,focused)->{
            if(changingFocus)return;
            updateAddress();
            if(focused)address.selectAll();
            go.setGlyph(focused?"go":"reload",focused?"Перейти":"Обновить");
        });
        root.addView(toolbar,new LinearLayout.LayoutParams(-1,dp(56)));
        progress=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);progress.setMax(100);
        progress.setProgressTintList(ColorStateList.valueOf(ACCENT));
        progress.setProgressBackgroundTintList(ColorStateList.valueOf(FIELD));
        root.addView(progress,new LinearLayout.LayoutParams(-1,dp(2)));
        buildFindPanel(root);
        content=new FrameLayout(this);root.addView(content,new LinearLayout.LayoutParams(-1,0,1));
        setContentView(root);root.requestFocus();
        webOnly=getPreferences(MODE_PRIVATE).getBoolean("web_only",true);CookieManager.getInstance().setAcceptCookie(true);
        apply(command("reset",0,""),true);
    }
    private WebView current(){return views.get(active);}
    private boolean allowed(String u){return u!=null&&nativeAllowed(u);}
    private void navigate(){
        JSONObject state=command(webOnly?"navigate_web":"navigate",active,address.getText().toString());
        if(!state.isNull("error"))return;
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(address.getWindowToken(),0);
        changingFocus=true;address.clearFocus();changingFocus=false;go.setGlyph("reload","Обновить");apply(state,true);
    }
    private void copyLink(String url){
        if(!allowed(url))return;
        ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
        if(clipboard!=null){clipboard.setPrimaryClip(ClipData.newPlainText("URL",url));Toast.makeText(this,"Адрес скопирован",Toast.LENGTH_SHORT).show();}
    }
    private void shareLink(String url){
        if(!allowed(url))return;
        Intent intent=new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT,url);
        startActivity(Intent.createChooser(intent,"Поделиться ссылкой"));
    }
    private void pasteAndGo(){
        ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
        ClipData data=clipboard==null?null:clipboard.getPrimaryClip();
        if(data==null||data.getItemCount()==0){Toast.makeText(this,"Буфер обмена пуст",Toast.LENGTH_SHORT).show();return;}
        CharSequence value=data.getItemAt(0).getText();
        if(value==null&&data.getItemAt(0).getUri()!=null)value=data.getItemAt(0).getUri().toString();
        if(value==null||value.length()>8192||value.toString().trim().isEmpty()){Toast.makeText(this,"Нет подходящего текста в буфере",Toast.LENGTH_SHORT).show();return;}
        JSONObject state=command(webOnly?"navigate_web":"navigate",active,value.toString());
        if(state.isNull("error"))apply(state,true);
    }
    private void linkMenu(WebView source,String url){
        if(destroyed||source!=current()||!allowed(url))return;
        TextView preview=label(url,13,MUTED);preview.setMaxLines(3);preview.setEllipsize(TextUtils.TruncateAt.END);preview.setPadding(dp(24),dp(8),dp(24),dp(4));
        String[] actions={"Открыть в новой вкладке","Открыть в фоновой вкладке","Копировать ссылку","Поделиться ссылкой"};
        new AlertDialog.Builder(this).setTitle("Ссылка").setView(preview).setItems(actions,(d,i)->{
            if(destroyed||source!=current())return;
            if(i==0){apply(command("open_link",0,url),true);}
            else if(i==1){
                JSONObject state=command("open_background",0,url);
                if(state.isNull("error")){apply(state,false);Toast.makeText(this,"Вкладка добавлена в фоне",Toast.LENGTH_SHORT).show();}
            }else if(i==2){copyLink(url);}else if(i==3){shareLink(url);}
        }).setNegativeButton("Отмена",null).show();
    }
    private boolean longPressLink(WebView source){
        if(source!=current()||destroyed)return false;
        WebView.HitTestResult hit=source.getHitTestResult();if(hit==null)return false;
        int type=hit.getType();
        if(type==WebView.HitTestResult.SRC_ANCHOR_TYPE&&allowed(hit.getExtra())){
            linkMenu(source,hit.getExtra());return true;
        }
        // Linked images need the anchor URL, not the image's src.
        if(type==WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE||type==WebView.HitTestResult.SRC_ANCHOR_TYPE){
            final String original=source.getUrl();
            Handler answer=new Handler(Looper.getMainLooper(),msg->{
                String url=msg.getData().getString("url");
                if(!destroyed&&source==current()&&Objects.equals(original,source.getUrl())&&allowed(url))linkMenu(source,url);
                return true;
            });
            source.requestFocusNodeHref(Message.obtain(answer,1));return true;
        }
        // Leave selection, text input and ordinary images to WebView.
        return false;
    }
    private void buildFindPanel(LinearLayout root){
        findPanel=new LinearLayout(this);findPanel.setGravity(Gravity.CENTER_VERTICAL);findPanel.setPadding(dp(8),0,dp(4),0);
        findInput=new EditText(this);findInput.setId(0x1020108);findInput.setSingleLine(true);findInput.setTextSize(15);findInput.setHint("Найти на странице");findInput.setTextColor(INK);findInput.setBackground(shape(FIELD,14));findInput.setPadding(dp(10),0,dp(6),0);
        findInput.setImeOptions(EditorInfo.IME_ACTION_SEARCH|EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        findStatus=label("",12,MUTED);findStatus.setId(0x1020109);findStatus.setGravity(Gravity.CENTER);
        findPanel.addView(findInput,new LinearLayout.LayoutParams(0,dp(44),1));
        findPanel.addView(findStatus,new LinearLayout.LayoutParams(dp(54),dp(44)));
        findPanel.addView(icon("up","Предыдущее совпадение",()->{if(findTarget!=null)findTarget.findNext(false);}),new LinearLayout.LayoutParams(dp(44),dp(48)));
        findPanel.addView(icon("down","Следующее совпадение",()->{if(findTarget!=null)findTarget.findNext(true);}),new LinearLayout.LayoutParams(dp(44),dp(48)));
        ChromeButton close=icon("close","Закрыть поиск",()->closeFind(true));close.setId(0x102010a);
        findPanel.addView(close,new LinearLayout.LayoutParams(dp(44),dp(48)));
        findInput.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){
                if(pendingFind!=null)uiHandler.removeCallbacks(pendingFind);
                String query=s.toString();WebView target=findTarget;
                if(target==null)return;
                findStatus.setText("");
                pendingFind=()->{pendingFind=null;if(findTarget!=target)return;if(query.isEmpty()){target.clearMatches();findStatus.setText("");}else target.findAllAsync(query);};
                uiHandler.postDelayed(pendingFind,180);
            }
            public void afterTextChanged(Editable s){}
        });
        findInput.setOnEditorActionListener((v,a,event)->{if(a==EditorInfo.IME_ACTION_SEARCH){((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(findInput.getWindowToken(),0);if(findTarget!=null)findTarget.requestFocus();return true;}return false;});
        findPanel.setVisibility(View.GONE);root.addView(findPanel,new LinearLayout.LayoutParams(-1,dp(50)));
    }
    private void openFind(){
        WebView w=current();if(w==null)return;
        if(findTarget==w){findInput.requestFocus();((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).showSoftInput(findInput,InputMethodManager.SHOW_IMPLICIT);return;}
        closeFind(false);findTarget=w;
        w.setFindListener((ordinal,count,done)->{if(findTarget==w&&done)findStatus.setText(findInput.length()==0?"":(count==0?"0":(ordinal+1)+"/"+count));});
        findPanel.setVisibility(View.VISIBLE);findInput.requestFocus();
        findInput.post(()->{if(findTarget==w)((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).showSoftInput(findInput,InputMethodManager.SHOW_IMPLICIT);});
    }
    private void closeFind(boolean focusPage){
        if(pendingFind!=null){uiHandler.removeCallbacks(pendingFind);pendingFind=null;}
        if(findTarget==null)return;
        WebView old=findTarget;findTarget=null;old.setFindListener(null);old.clearMatches();
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(findInput.getWindowToken(),0);
        findInput.setText("");findStatus.setText("");findPanel.setVisibility(View.GONE);
        if(focusPage&&current()!=null)current().requestFocus();
    }
    private void menu(){
        PopupMenu popup=new PopupMenu(this,overflow);
        Menu menu=popup.getMenu();
        WebView w=current();
        menu.add(0,1,0,"Вперёд").setEnabled(w!=null&&w.canGoForward());
        menu.add(0,2,1,"Главная Google");
        menu.add(0,3,2,"Новая вкладка");
        menu.add(0,4,3,"Копировать адрес").setEnabled(!addressUrl.isEmpty());
        menu.add(0,5,4,webOnly?"Обычный поиск Google":"Облегчённый Google (Веб)");
        menu.add(0,6,5,"Очистить cookies и кэш");
        menu.add(0,8,3,"Вставить и перейти");
        menu.add(0,9,4,"Поделиться страницей").setEnabled(allowed(addressUrl));
        menu.add(0,10,5,"Найти на странице").setEnabled(w!=null);
        menu.add(0,11,6,"Вернуть закрытую вкладку").setEnabled(shownCount<6&&command("state",0,"").optBoolean("can_reopen"));
        menu.add(0,7,10,"О браузере");
        popup.setOnMenuItemClickListener(item->{
            switch(item.getItemId()){
                case 1:if(current()!=null&&current().canGoForward())current().goForward();break;
                case 2:apply(command("navigate",active,"https://www.google.com/"),true);break;
                case 3:apply(command("new",0,""),true);break;
                case 4:copyLink(addressUrl);break;
                case 5:webOnly=!webOnly;getPreferences(MODE_PRIVATE).edit().putBoolean("web_only",webOnly).apply();Toast.makeText(this,webOnly?"Google Веб: следующие запросы":"Google: обычный поиск",Toast.LENGTH_SHORT).show();break;
                case 6:new AlertDialog.Builder(this).setMessage("Удалить cookies всех вкладок и HTTP-кэш?").setNegativeButton("Отмена",null).setPositiveButton("Удалить",(x,y)->{CookieManager.getInstance().removeAllCookies(done->CookieManager.getInstance().flush());for(WebView view:views.values())view.clearCache(true);}).show();break;
                case 8:pasteAndGo();break;
                case 9:shareLink(addressUrl);break;
                case 10:openFind();break;
                case 11:apply(command("reopen",0,""),true);break;
                case 7:new AlertDialog.Builder(this).setTitle("Rowser 0.37").setMessage("Rust + Android System WebView (Chromium). Фоновые вкладки могут выгружаться при нехватке памяти.").setPositiveButton("OK",null).show();break;
            }return true;
        });popup.show();
    }
    private void showTabs(){
        JSONObject state=command("state",0,"");
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;
        LinearLayout rows=new LinearLayout(this);rows.setOrientation(LinearLayout.VERTICAL);rows.setPadding(dp(16),dp(4),dp(16),dp(12));
        ScrollView scroll=new ScrollView(this);scroll.addView(rows);scroll.setFillViewport(true);
        AlertDialog dialog=new AlertDialog.Builder(this).setTitle("Вкладки · "+list.length()).setView(scroll).setPositiveButton("Новая вкладка",(d,i)->apply(command("new",0,""),true)).setNegativeButton("Готово",null).create();
        for(int i=0;i<list.length();i++){
            JSONObject t=list.optJSONObject(i);if(t==null)continue;int id=t.optInt("id");
            LinearLayout row=new LinearLayout(this);row.setGravity(Gravity.CENTER_VERTICAL);row.setBackground(ripple(id==active?0xffe6f0f7:FIELD,14));
            LinearLayout info=new LinearLayout(this);info.setOrientation(LinearLayout.VERTICAL);info.setGravity(Gravity.CENTER_VERTICAL);info.setPadding(dp(14),dp(10),dp(8),dp(10));
            TextView title=label(t.optString("title","Вкладка"),15,INK);title.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));title.setMaxLines(2);title.setEllipsize(TextUtils.TruncateAt.END);
            String url=t.optString("url");String host=Uri.parse(url).getHost();
            TextView subtitle=label((id==active?"Активна · ":!views.containsKey(id)?"Не загружена · ":"")+(host==null?url:host),12,MUTED);subtitle.setSingleLine(true);subtitle.setEllipsize(TextUtils.TruncateAt.END);
            info.addView(title);info.addView(subtitle);
            info.setContentDescription(title.getText()+" · "+subtitle.getText());
            info.setId(0x1020200+i);
            info.setOnClickListener(v->{dialog.dismiss();apply(command("select",id,""),false);});
            row.addView(info,new LinearLayout.LayoutParams(0,-2,1));
            ChromeButton close=icon("close","Закрыть вкладку",()->{dialog.dismiss();apply(command("close",id,""),false);showTabs();});
            close.setEnabled(list.length()>1);row.addView(close,new LinearLayout.LayoutParams(dp(48),dp(48)));
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);lp.setMargins(0,dp(4),0,dp(4));rows.addView(row,lp);
        }
        dialog.show();dialog.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(list.length()<6);
    }
    private String savedUrl(JSONObject state,int id){
        JSONArray list=state.optJSONArray("tabs");if(list!=null)for(int i=0;i<list.length();i++){JSONObject t=list.optJSONObject(i);if(t!=null&&t.optInt("id")==id)return t.optString("url");}
        return "https://www.google.com/";
    }
    private void apply(JSONObject state,boolean doLoad){
        if(!state.isNull("error"))return;
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;
        if(doLoad||state.optInt("active")!=active)closeFind(false);
        Set<Integer> ids=new HashSet<>();
        for(int i=0;i<list.length();i++){JSONObject t=list.optJSONObject(i);if(t!=null)ids.add(t.optInt("id"));}
        for(Integer id:new ArrayList<>(views.keySet())){
            if(!ids.contains(id)){releaseView(id);lastUrls.remove(id);lastTitles.remove(id);}
        }
        int previous=active;active=state.optInt("active");
        WebView selected=current();boolean created=selected==null;
        if(created){selected=createView(active);views.put(active,selected);content.addView(selected,new FrameLayout.LayoutParams(-1,-1));}
        for(Map.Entry<Integer,WebView> pair:views.entrySet()){
            WebView w=pair.getValue();boolean show=pair.getKey()==active;
            w.setId(show?0x1020103:View.NO_ID);
            if(show){if(w.getVisibility()!=View.VISIBLE)w.setVisibility(View.VISIBLE);if(previous!=active||created)w.onResume();}
            else if(w.getVisibility()!=View.GONE){w.onPause();w.setVisibility(View.GONE);}
        }
        if(shownCount!=list.length()){shownCount=list.length();tabCount.setCount(shownCount);}
        if(address.hasFocus()){changingFocus=true;address.clearFocus();changingFocus=false;go.setGlyph("reload","Обновить");}
        if((doLoad&&!state.isNull("load"))||created){
            String url=doLoad&&!state.isNull("load")?state.optString("load"):savedUrl(state,active);
            if(allowed(url)){showAddress(url);selected.loadUrl(url);selected.requestFocus();}
        }else{showAddress(selected.getUrl()==null?savedUrl(state,active):selected.getUrl());}
        updateNav();
    }
    private void releaseView(int id){
        lastUrls.remove(id);lastTitles.remove(id);
        WebView w=views.remove(id);if(w==null)return;
        if(findTarget==w)closeFind(false);
        content.removeView(w);w.stopLoading();w.destroy();
    }
    @Override public void onTrimMemory(int level){
        super.onTrimMemory(level);
        // Keep the active page intact. On severe pressure, retain background tab metadata
        // in Rust and restore the URL when selected. In-page state/history may be lost.
        if(level==android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL
           ||level>=android.content.ComponentCallbacks2.TRIM_MEMORY_BACKGROUND){
            for(Integer id:new ArrayList<>(views.keySet()))if(id!=active)releaseView(id);
        }
    }
    private void updateNav(){
        WebView w=current();back.setEnabled(w!=null&&w.canGoBack());
        if(w!=null){int n=w.getProgress();if(progress.getProgress()!=n)progress.setProgress(n);int visible=n<100?View.VISIBLE:View.INVISIBLE;if(progress.getVisibility()!=visible)progress.setVisibility(visible);}else progress.setVisibility(View.INVISIBLE);
    }
    private void pageChanged(int id,String url){
        if(destroyed||!views.containsKey(id))return;
        if(url!=null&&!url.equals(lastUrls.get(id))&&allowed(url)){lastUrls.put(id,url);command("url",id,url);}
        if(id==active){if(url!=null&&allowed(url))showAddress(url);updateNav();}
    }
    private WebView createView(int id){
        WebView w=new WebView(this);w.setId(0x1020103);WebSettings s=w.getSettings();
        w.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT,true);
        w.setOnLongClickListener(v->longPressLink(w));
        s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setUseWideViewPort(true);s.setLoadWithOverviewMode(true);
        s.setBuiltInZoomControls(true);s.setDisplayZoomControls(false);s.setAllowFileAccess(false);s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setSafeBrowsingEnabled(true);
        s.setSupportMultipleWindows(false);s.setJavaScriptCanOpenWindowsAutomatically(false);s.setGeolocationEnabled(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(w,false);
        // Keep the installed WebView's genuine user agent. No script bridge.
        w.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest request){
                return request.isForMainFrame()&&!allowed(request.getUrl().toString());
            }
            @Override public void onPageStarted(WebView view,String url,android.graphics.Bitmap icon){if(findTarget==view)closeFind(false);pageChanged(id,url);}
            @Override public void doUpdateVisitedHistory(WebView view,String url,boolean reload){pageChanged(id,url);}
            @Override public void onPageFinished(WebView view,String url){pageChanged(id,url);}
            @Override public void onReceivedSslError(WebView view,SslErrorHandler handler,SslError error){handler.cancel();}
            @Override public boolean onRenderProcessGone(WebView view,RenderProcessGoneDetail detail){
                if(findTarget==view){findTarget=null;if(pendingFind!=null){uiHandler.removeCallbacks(pendingFind);pendingFind=null;}findInput.setText("");findStatus.setText("");findPanel.setVisibility(View.GONE);}
                content.removeView(view);views.remove(id);lastUrls.remove(id);lastTitles.remove(id);view.destroy();
                if(!destroyed&&id==active){
                    // Wait for user interaction before recreating a crashed renderer.
                    Toast.makeText(MainActivity.this,"Веб-движок остановлен. Выберите вкладку снова.",Toast.LENGTH_LONG).show();
                    updateNav();
                }return true;
            }
        });
        w.setWebChromeClient(new WebChromeClient(){
            @Override public void onProgressChanged(WebView view,int n){if(!destroyed&&id==active)updateNav();}
            @Override public void onReceivedTitle(WebView view,String title){
                if(destroyed||!views.containsKey(id)||title==null||title.equals(lastTitles.get(id)))return;
                lastTitles.put(id,title);command("title",id,title);
                // Titles are read from Rust only when the tab list is opened.
            }
            @Override public void onPermissionRequest(PermissionRequest request){request.deny();}
        });
        w.setDownloadListener((url,ua,disposition,mime,length)->Toast.makeText(this,"Загрузка файлов пока не поддерживается",Toast.LENGTH_SHORT).show());
        return w;
    }
    @Override public void onBackPressed(){if(findTarget!=null){closeFind(true);return;}if(address.hasFocus()){address.clearFocus();WebView page=current();if(page!=null)page.requestFocus();return;}WebView w=current();if(w!=null&&w.canGoBack())w.goBack();else super.onBackPressed();}
    @Override protected void onPause(){super.onPause();WebView w=current();if(w!=null)w.onPause();CookieManager.getInstance().flush();}
    @Override protected void onResume(){super.onResume();WebView w=current();if(w!=null)w.onResume();}
    @Override protected void onDestroy(){destroyed=true;closeFind(false);uiHandler.removeCallbacksAndMessages(null);for(WebView w:views.values()){content.removeView(w);w.stopLoading();w.destroy();}views.clear();super.onDestroy();}
}
