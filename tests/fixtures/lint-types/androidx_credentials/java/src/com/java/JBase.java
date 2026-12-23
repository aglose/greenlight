package com.java;
import android.app.Activity;
import android.content.*;
public class JBase extends Activity {
  public MutableContextWrapper wrapped;
  public MutableContextWrapper getWrapper() { return null; }
  public Context raw;
  public Activity getHost() { return null; }
  @Override public Context getBaseContext() { return null; }
  public static class CredentialManager { public Object getCredential(Context context, Object r) { return null; } }
  public class Context2 extends MutableContextWrapper { Context2() { super(null); } }
}
