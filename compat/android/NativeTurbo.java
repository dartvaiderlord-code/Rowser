package org.rowser.compat;

import android.webkit.WebView;
import android.webkit.WebSettings;
import androidx.webkit.WebViewFeature;
import androidx.webkit.WebViewCompat;
import androidx.webkit.WebSettingsCompat;
import androidx.webkit.BackForwardCacheSettings;

/** Optional provider features; called only after a real WebView exists. */
final class NativeTurbo {
    private boolean probed,backForward,bounded,preconnect;
    void probe(){
        if(probed)return;
        probed=true;
        try{
            backForward=WebViewFeature.isFeatureSupported(WebViewFeature.BACK_FORWARD_CACHE);
            bounded=backForward&&WebViewFeature.isFeatureSupported(WebViewFeature.BACK_FORWARD_CACHE_SETTINGS_EXPERIMENTAL_V3);
            preconnect=WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)&&WebViewFeature.isFeatureSupported(WebViewFeature.PRECONNECT);
        }catch(RuntimeException|LinkageError failure){
            backForward=false;bounded=false;preconnect=false;
        }
    }
    boolean supportsBounded(){return bounded;}
    boolean supportsPreconnect(){return preconnect;}
    boolean configure(WebView page,int slots){
        if(!backForward)return false;
        WebSettings settings=page.getSettings();
        try{
            if(slots<=0||!bounded){
                WebSettingsCompat.setBackForwardCacheEnabled(settings,false);
                return false;
            }
            BackForwardCacheSettings config=WebSettingsCompat.getBackForwardCacheSettings(settings);
            config.setMaxPagesInCache(slots);
            config.setTimeoutSeconds(60L);
            WebSettingsCompat.setBackForwardCacheEnabled(settings,true);
            return WebSettingsCompat.getBackForwardCacheEnabled(settings);
        }catch(RuntimeException|LinkageError failure){
            try{WebSettingsCompat.setBackForwardCacheEnabled(settings,false);}catch(RuntimeException|LinkageError ignored){}
            android.util.Log.w("RustyTurbo","Provider rejected bounded history",failure);
            bounded=false;
            return false;
        }
    }
    boolean preconnect(WebView page,String origin){
        if(!preconnect)return false;
        try{
            WebViewCompat.getProfile(page).preconnect(origin);
            return true;
        }catch(RuntimeException|LinkageError failure){preconnect=false;return false;}
    }
}
