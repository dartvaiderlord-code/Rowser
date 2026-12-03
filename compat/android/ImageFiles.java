package org.rowser.compat;

import android.content.Context;
import android.content.ContentValues;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.SystemClock;
import android.provider.MediaStore;
import java.io.*;
import java.net.*;
import java.util.*;

final class ImageFiles {
    private static final long LIMIT=16L*1024*1024;
    private static final int TIMEOUT=5000;
    private static final int MAX_DIMENSION=8192;
    private static final long MAX_PIXELS=32L*1024*1024;
    static final class Image {
        final File file;final String mime;final String ext;
        Image(File file,String mime,String ext){this.file=file;this.mime=mime;this.ext=ext;}
        Uri clipboardUri(){return new Uri.Builder().scheme("content").authority(ImageClipboardProvider.AUTHORITY).appendPath(file.getName()).build();}
    }
    private static URL checked(String raw)throws IOException{
        try{
            if(raw==null||raw.length()>8192)throw new IOException("Недопустимый адрес");
            URI uri=new URI(raw);String scheme=uri.getScheme();
            if(uri.getHost()==null||uri.getRawUserInfo()!=null||
               (!"https".equalsIgnoreCase(scheme)&&!"http".equalsIgnoreCase(scheme)))
                throw new IOException("Поддерживаются только HTTP и HTTPS");
            return uri.toURL();
        }catch(URISyntaxException|IllegalArgumentException e){throw new IOException("Некорректный адрес");}
    }
    private static String extension(String mime){
        if(mime==null)return null;
        switch(mime){
            case "image/png":return "png";
            case "image/jpeg":return "jpg";
            case "image/gif":return "gif";
            case "image/webp":return "webp";
            case "image/bmp":case "image/x-ms-bmp":return "bmp";
            case "image/heif":case "image/heic":return "heic";
            case "image/avif":return "avif";
            default:return null;
        }
    }
    static Image fetch(Context context,String raw,String ua)throws IOException{
        File dir=new File(context.getCacheDir(),"rowser-images");
        if(!dir.isDirectory()&&!dir.mkdirs())throw new IOException("Нет доступа к кэшу");
        File temp=File.createTempFile("pending-",".tmp",dir);
        boolean completed=false;
        try{
            URL url=checked(raw);long deadline=SystemClock.elapsedRealtime()+20000;
            for(int redirects=0;;redirects++){
                if(Thread.currentThread().isInterrupted()||SystemClock.elapsedRealtime()>=deadline)throw new IOException("Время загрузки истекло");
                HttpURLConnection c=(HttpURLConnection)url.openConnection();
                try{
                    int timeout=(int)Math.max(1,Math.min(TIMEOUT,deadline-SystemClock.elapsedRealtime()));
                    c.setConnectTimeout(timeout);c.setReadTimeout(timeout);
                    c.setInstanceFollowRedirects(false);c.setUseCaches(false);
                    c.setRequestProperty("Accept","image/*");
                    if(ua!=null&&!ua.isEmpty())c.setRequestProperty("User-Agent",ua);
                    // Do not export WebView cookies, Authorization or referrers.
                    int status=c.getResponseCode();
                    if(status==301||status==302||status==303||status==307||status==308){
                        String location=c.getHeaderField("Location");
                        if(redirects>=3||location==null)throw new IOException("Слишком много перенаправлений");
                        URL next=checked(new URL(url,location).toString());
                        if("https".equalsIgnoreCase(url.getProtocol())&&!"https".equalsIgnoreCase(next.getProtocol()))throw new IOException("Небезопасное перенаправление");
                        url=next;continue;
                    }
                    if(status!=200)throw new IOException("Сервер вернул HTTP "+status);
                    if(c.getContentLengthLong()>LIMIT)throw new IOException("Изображение больше 16 МиБ");
                    try(InputStream input=c.getInputStream();OutputStream output=new BufferedOutputStream(new FileOutputStream(temp))){
                        byte[] buffer=new byte[16384];long count=0;
                        for(;;){
                            if(Thread.currentThread().isInterrupted()||SystemClock.elapsedRealtime()>=deadline)throw new IOException("Время загрузки истекло");
                            c.setReadTimeout((int)Math.max(1,Math.min(TIMEOUT,deadline-SystemClock.elapsedRealtime())));
                            int n=input.read(buffer);if(n<0)break;
                            count+=n;if(count>LIMIT)throw new IOException("Изображение больше 16 МиБ");
                            output.write(buffer,0,n);
                        }
                    }
                    break;
                }finally{c.disconnect();}
            }
            // Inspect bounds and MIME without allocating a full-size bitmap.
            BitmapFactory.Options options=new BitmapFactory.Options();options.inJustDecodeBounds=true;
            BitmapFactory.decodeFile(temp.getAbsolutePath(),options);
            String ext=extension(options.outMimeType);
            if(ext==null||options.outWidth<=0||options.outHeight<=0)throw new IOException("Неподдерживаемый формат изображения");
            if(options.outWidth>MAX_DIMENSION||options.outHeight>MAX_DIMENSION||(long)options.outWidth*options.outHeight>MAX_PIXELS)
                throw new IOException("Слишком большое разрешение изображения");
            File file=new File(dir,"image-"+UUID.randomUUID()+"."+ext);
            if(!temp.renameTo(file))throw new IOException("Не удалось сохранить изображение");
            completed=true;
            return new Image(file,ImageClipboardProvider.mime(file.getName()),ext);
        }finally{if(!completed)temp.delete();}
    }
    static void prune(Context context,File keep){
        File dir=new File(context.getCacheDir(),"rowser-images");
        File[] files=dir.listFiles(f->f.isFile()&&f.getName().startsWith("image-")&&!f.equals(keep));
        if(files==null)return;
        Arrays.sort(files,(a,b)->Long.compare(b.lastModified(),a.lastModified()));
        // Keep the new clipboard image and at most two preceding images.
        for(int i=2;i<files.length;i++)files[i].delete();
        File[] stale=dir.listFiles(f->f.isFile()&&f.getName().startsWith("pending-")&&System.currentTimeMillis()-f.lastModified()>3600000);
        if(stale!=null)for(File file:stale)file.delete();
    }
    static void saveToPictures(Context context,Image image)throws IOException{
        if(Build.VERSION.SDK_INT<29)throw new IOException("Сохранение в галерею доступно с Android 10");
        ContentValues values=new ContentValues();
        values.put(MediaStore.Images.Media.DISPLAY_NAME,"Rowser-"+UUID.randomUUID()+"."+image.ext);
        values.put(MediaStore.Images.Media.MIME_TYPE,image.mime);
        values.put(MediaStore.Images.Media.RELATIVE_PATH,Environment.DIRECTORY_PICTURES+"/Rowser/");
        values.put(MediaStore.Images.Media.IS_PENDING,1);
        Uri uri=context.getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI,values);
        if(uri==null)throw new IOException("Не удалось создать файл в галерее");
        boolean ok=false;
        try{
            try(InputStream in=new FileInputStream(image.file);OutputStream out=context.getContentResolver().openOutputStream(uri,"w")){
                if(out==null)throw new IOException("Нет доступа к файлу");
                byte[] buffer=new byte[16384];int n;while((n=in.read(buffer))!=-1)out.write(buffer,0,n);
            }
            values.clear();values.put(MediaStore.Images.Media.IS_PENDING,0);
            if(context.getContentResolver().update(uri,values,null,null)!=1)throw new IOException("Не удалось завершить сохранение");
            ok=true;
        }finally{if(!ok)context.getContentResolver().delete(uri,null,null);}
    }
}
