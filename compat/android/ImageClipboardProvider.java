package org.rowser.compat;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.ClipDescription;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;

// Private, read-only provider. Android grants temporary read access to clipboard
// recipients; no general filesystem or arbitrary path access.
public final class ImageClipboardProvider extends ContentProvider {
    static final String AUTHORITY="org.rowser.compat.clipimages";
    @Override public boolean onCreate(){return true;}
    private File resolve(Uri uri){
        if(!"content".equals(uri.getScheme())||!AUTHORITY.equals(uri.getAuthority())||uri.getPathSegments().size()!=1)return null;
        String name=uri.getLastPathSegment();
        if(name==null||!name.matches("image-[a-f0-9-]{36}\\.(png|jpg|gif|webp|bmp|heic|avif)"))return null;
        File file=new File(new File(getContext().getCacheDir(),"rowser-images"),name);
        return file.isFile()?file:null;
    }
    static String mime(String filename){
        if(filename.endsWith(".jpg"))return "image/jpeg";
        if(filename.endsWith(".png"))return "image/png";
        if(filename.endsWith(".gif"))return "image/gif";
        if(filename.endsWith(".webp"))return "image/webp";
        if(filename.endsWith(".bmp"))return "image/bmp";
        if(filename.endsWith(".heic"))return "image/heic";
        if(filename.endsWith(".avif"))return "image/avif";
        return null;
    }
    @Override public String getType(Uri uri){File file=resolve(uri);return file==null?null:mime(file.getName());}
    @Override public String[] getStreamTypes(Uri uri,String filter){
        String type=getType(uri);
        return type!=null&&ClipDescription.compareMimeTypes(type,filter)?new String[]{type}:null;
    }
    @Override public Cursor query(Uri uri,String[] projection,String selection,String[] args,String sort){
        File file=resolve(uri);
        String[] columns=projection==null?new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE}:projection;
        MatrixCursor cursor=new MatrixCursor(columns);
        if(file==null)return cursor;
        Object[] row=new Object[columns.length];
        for(int i=0;i<columns.length;i++){
            if(OpenableColumns.DISPLAY_NAME.equals(columns[i]))row[i]=file.getName();
            else if(OpenableColumns.SIZE.equals(columns[i]))row[i]=file.length();
        }
        cursor.addRow(row);return cursor;
    }
    @Override public ParcelFileDescriptor openFile(Uri uri,String mode)throws FileNotFoundException{
        File file=resolve(uri);
        if(file==null||!"r".equals(mode))throw new FileNotFoundException("Image unavailable");
        return ParcelFileDescriptor.open(file,ParcelFileDescriptor.MODE_READ_ONLY);
    }
    @Override public Uri insert(Uri uri,ContentValues values){throw new UnsupportedOperationException();}
    @Override public int update(Uri uri,ContentValues values,String selection,String[] args){throw new UnsupportedOperationException();}
    @Override public int delete(Uri uri,String selection,String[] args){throw new UnsupportedOperationException();}
}
