package org.rowser.compat;
import android.app.*;
import android.os.Bundle;
import android.graphics.Color;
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
    private final Map<Integer,Button> tabButtons=new HashMap<>();
    private final Map<Integer,String> lastUrls=new HashMap<>(),lastTitles=new HashMap<>();
    private boolean webOnly=false;
    private int active=0;
    private LinearLayout tabs;
    private FrameLayout content;
    private EditText address;
    private ProgressBar progress;
    private Button back,forward;
    private boolean destroyed=false;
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
    private Button button(String text,String label,Runnable action){
        Button b=new Button(this);b.setText(text);b.setContentDescription(label);b.setAllCaps(false);
        b.setMinWidth(0);b.setMinimumWidth(0);b.setPadding(dp(6),0,dp(6),0);
        b.setOnClickListener(v->action.run());return b;
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        getWindow().setStatusBarColor(Color.rgb(25,35,48));getWindow().setNavigationBarColor(Color.rgb(25,35,48));
        WebView.setWebContentsDebuggingEnabled(false);
        LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);root.setBackgroundColor(Color.WHITE);
        HorizontalScrollView tabScroll=new HorizontalScrollView(this);tabScroll.setHorizontalScrollBarEnabled(false);
        tabs=new LinearLayout(this);tabs.setOrientation(LinearLayout.HORIZONTAL);tabScroll.addView(tabs);
        root.addView(tabScroll,new LinearLayout.LayoutParams(-1,dp(44)));
        LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER_VERTICAL);
        back=button("‹","Назад",()->{WebView w=current();if(w!=null&&w.canGoBack())w.goBack();});
        forward=button("›","Вперёд",()->{WebView w=current();if(w!=null&&w.canGoForward())w.goForward();});
        back.setId(0x1020104);forward.setId(0x1020105);
        bar.addView(back,new LinearLayout.LayoutParams(dp(36),dp(48)));
        bar.addView(forward,new LinearLayout.LayoutParams(dp(36),dp(48)));
        bar.addView(button("↻","Обновить",()->{WebView w=current();if(w!=null)w.reload();}),new LinearLayout.LayoutParams(dp(40),dp(48)));
        address=new EditText(this);address.setId(0x1020101);address.setSingleLine(true);address.setTextSize(15);
        address.setHint("Адрес или поиск Google");address.setInputType(android.text.InputType.TYPE_CLASS_TEXT);
        address.setImeOptions(EditorInfo.IME_ACTION_GO);address.setSelectAllOnFocus(true);
        address.setOnEditorActionListener((v,action,event)->{
            if(action==EditorInfo.IME_ACTION_GO||(event!=null&&event.getKeyCode()==KeyEvent.KEYCODE_ENTER&&event.getAction()==KeyEvent.ACTION_UP)){navigate();return true;}return false;
        });
        bar.addView(address,new LinearLayout.LayoutParams(0,dp(48),1));
        Button go=button("→","Перейти",()->navigate());go.setId(0x1020102);bar.addView(go,new LinearLayout.LayoutParams(dp(40),dp(48)));
        bar.addView(button("⋮","Меню",this::menu),new LinearLayout.LayoutParams(dp(38),dp(48)));
        root.addView(bar,new LinearLayout.LayoutParams(-1,dp(48)));
        progress=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);progress.setMax(100);
        root.addView(progress,new LinearLayout.LayoutParams(-1,dp(3)));
        content=new FrameLayout(this);root.addView(content,new LinearLayout.LayoutParams(-1,0,1));
        setContentView(root);webOnly=getPreferences(MODE_PRIVATE).getBoolean("web_only",false);CookieManager.getInstance().setAcceptCookie(true);
        apply(command("reset",0,""),true);
    }
    private WebView current(){return views.get(active);}
    private boolean allowed(String u){return u!=null&&nativeAllowed(u);}
    private void navigate(){
        JSONObject state=command(webOnly?"navigate_web":"navigate",active,address.getText().toString());
        if(!state.isNull("error"))return;
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(address.getWindowToken(),0);
        address.clearFocus();apply(state,true);
    }
    private void menu(){
        String[] items={"Главная Google","Новая вкладка","Закрыть вкладку","Очистить cookies и кэш",webOnly?"Обычный поиск Google":"Облегчённый Google (Веб)","О браузере"};
        new AlertDialog.Builder(this).setItems(items,(d,i)->{
            if(i==0){apply(command("navigate",active,"https://www.google.com/"),true);}
            else if(i==1){apply(command("new",0,""),true);}
            else if(i==2){apply(command("close",active,""),false);}
            else if(i==3){new AlertDialog.Builder(this).setMessage("Удалить cookies всех вкладок и HTTP-кэш?").setNegativeButton("Отмена",null).setPositiveButton("Удалить",(x,y)->{CookieManager.getInstance().removeAllCookies(done->CookieManager.getInstance().flush());for(WebView w:views.values())w.clearCache(true);}).show();}
            else if(i==4){webOnly=!webOnly;getPreferences(MODE_PRIVATE).edit().putBoolean("web_only",webOnly).apply();Toast.makeText(this,webOnly?"Google Веб: следующие запросы":"Google: обычный поиск",Toast.LENGTH_SHORT).show();}
            else{new AlertDialog.Builder(this).setTitle("Rowser 0.35").setMessage("Управление браузером: Rust. Веб-движок: Android System WebView (Chromium). Фоновые вкладки могут выгружаться при нехватке памяти.").setPositiveButton("OK",null).show();}
        }).show();
    }
    private String savedUrl(JSONObject state,int id){
        JSONArray list=state.optJSONArray("tabs");if(list!=null)for(int i=0;i<list.length();i++){JSONObject t=list.optJSONObject(i);if(t!=null&&t.optInt("id")==id)return t.optString("url");}
        return "https://www.google.com/";
    }
    private void apply(JSONObject state,boolean doLoad){
        if(!state.isNull("error"))return;
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;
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
            if(show){if(w.getVisibility()!=View.VISIBLE)w.setVisibility(View.VISIBLE);if(previous!=active||created)w.onResume();}
            else if(w.getVisibility()!=View.GONE){w.onPause();w.setVisibility(View.GONE);}
        }
        if(previous!=active||created||tabButtons.size()!=list.length())renderTabs(state);
        if((doLoad&&!state.isNull("load"))||created){
            String url=doLoad&&!state.isNull("load")?state.optString("load"):savedUrl(state,active);
            if(allowed(url)){address.setText(url);selected.loadUrl(url);selected.requestFocus();}
        }else{address.setText(selected.getUrl()==null?savedUrl(state,active):selected.getUrl());}
        updateNav();
    }
    private void renderTabs(JSONObject state){
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;tabs.removeAllViews();tabButtons.clear();
        for(int i=0;i<list.length();i++){
            JSONObject t=list.optJSONObject(i);if(t==null)continue;int id=t.optInt("id");
            String title=t.optString("title","Вкладка");
            Button tab=button(tabLabel(id,title),"Вкладка "+(i+1),()->apply(command("select",id,""),false));
            tab.setSingleLine(true);tabButtons.put(id,tab);tabs.addView(tab,new LinearLayout.LayoutParams(dp(124),dp(44)));
            if(id==active&&list.length()>1)tabs.addView(button("×","Закрыть вкладку",()->apply(command("close",id,""),false)),new LinearLayout.LayoutParams(dp(34),dp(44)));
        }
        tabs.addView(button("+","Новая вкладка",()->apply(command("new",0,""),true)),new LinearLayout.LayoutParams(dp(44),dp(44)));
    }
    private String tabLabel(int id,String title){
        if(title==null||title.isEmpty())title="Вкладка";
        if(title.codePointCount(0,title.length())>22)title=title.substring(0,title.offsetByCodePoints(0,22))+"…";
        return (id==active?"● ":"")+title;
    }
    private void releaseView(int id){
        lastUrls.remove(id);lastTitles.remove(id);
        WebView w=views.remove(id);if(w==null)return;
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
        WebView w=current();back.setEnabled(w!=null&&w.canGoBack());forward.setEnabled(w!=null&&w.canGoForward());
        if(w!=null){progress.setProgress(w.getProgress());progress.setVisibility(w.getProgress()<100?View.VISIBLE:View.INVISIBLE);}
    }
    private void pageChanged(int id,String url){
        if(destroyed||!views.containsKey(id))return;
        if(url!=null&&!url.equals(lastUrls.get(id))&&allowed(url)){lastUrls.put(id,url);command("url",id,url);}
        if(id==active){if(!address.hasFocus()&&url!=null&&!url.contentEquals(address.getText()))address.setText(url);updateNav();}
    }
    private WebView createView(int id){
        WebView w=new WebView(this);w.setId(0x1020103);WebSettings s=w.getSettings();
        w.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT,true);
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
            @Override public void onPageStarted(WebView view,String url,android.graphics.Bitmap icon){pageChanged(id,url);}
            @Override public void doUpdateVisitedHistory(WebView view,String url,boolean reload){pageChanged(id,url);}
            @Override public void onPageFinished(WebView view,String url){pageChanged(id,url);}
            @Override public void onReceivedSslError(WebView view,SslErrorHandler handler,SslError error){handler.cancel();}
            @Override public boolean onRenderProcessGone(WebView view,RenderProcessGoneDetail detail){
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
                Button tab=tabButtons.get(id);if(tab!=null)tab.setText(tabLabel(id,title));
            }
            @Override public void onPermissionRequest(PermissionRequest request){request.deny();}
        });
        w.setDownloadListener((url,ua,disposition,mime,length)->Toast.makeText(this,"Загрузка файлов пока не поддерживается",Toast.LENGTH_SHORT).show());
        return w;
    }
    @Override public void onBackPressed(){WebView w=current();if(w!=null&&w.canGoBack())w.goBack();else super.onBackPressed();}
    @Override protected void onPause(){super.onPause();WebView w=current();if(w!=null)w.onPause();CookieManager.getInstance().flush();}
    @Override protected void onResume(){super.onResume();WebView w=current();if(w!=null)w.onResume();}
    @Override protected void onDestroy(){destroyed=true;for(WebView w:views.values()){content.removeView(w);w.stopLoading();w.destroy();}views.clear();super.onDestroy();}
}
