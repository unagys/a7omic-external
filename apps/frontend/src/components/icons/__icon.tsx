type icon_props = {
  class_name?: string;
  src: string;
};

/**begin icon */
export function __icon({ class_name = "size-5", src }: icon_props) {

  return (

    <span
      aria-hidden = "true"
      className   = {`block shrink-0 bg-current [mask-position:center] [mask-repeat:no-repeat] [mask-size:contain] [-webkit-mask-position:center] [-webkit-mask-repeat:no-repeat] [-webkit-mask-size:contain] ${class_name}`}
      style       = {{ WebkitMaskImage: `url("${src}")`, maskImage: `url("${src}")` }}
    />

  );

}
