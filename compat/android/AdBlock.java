package org.rowser.compat;

import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

// Small bundled domain filter. Match DNS label boundaries, not substrings.
// No external lists, per-request regex, network lookups, or mutable shared state.
final class AdBlock {
    private static final Set<String> DOMAINS=new HashSet<>(Arrays.asList(
        "doubleclick.net","googlesyndication.com","googleadservices.com",
        "adnxs.com","adsrvr.org","adform.net","advertising.com","pubmatic.com",
        "rubiconproject.com","openx.net","criteo.com","criteo.net",
        "taboola.com","outbrain.com","smartadserver.com","yieldmo.com",
        "bidswitch.net","casalemedia.com","indexexchange.com","amazon-adsystem.com",
        "adition.com","adroll.com","media.net","adcolony.com","inmobi.com",
        "ads.yahoo.com","adfox.ru","an.yandex.ru","ads.vk.com",
        "scorecardresearch.com","quantserve.com"));
    static boolean blocks(String host){
        if(host==null||host.length()>254)return false;
        String name=host.toLowerCase(Locale.ROOT);
        if(name.endsWith("."))name=name.substring(0,name.length()-1);
        for(;;){
            if(DOMAINS.contains(name))return true;
            int dot=name.indexOf('.');if(dot<0)return false;name=name.substring(dot+1);
        }
    }
    public static void main(String[] args){
        for(String h:new String[]{"doubleclick.net","A.B.DOUBLECLICK.NET.","an.yandex.ru","pagead2.googlesyndication.com"})
            if(!blocks(h))throw new AssertionError(h);
        for(String h:new String[]{"google.com","youtube.com","googlevideo.com","ytimg.com","yandex.ru","notdoubleclick.net","doubleclick.net.example.org","localhost"})
            if(blocks(h))throw new AssertionError(h);
        if(blocks(null))throw new AssertionError("null");
        System.out.println("AdBlock domain boundary tests PASS");
    }
}
